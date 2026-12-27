// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Token- and generation-correlated KMS presentation coordination.

use std::collections::{HashMap, HashSet};
use std::os::fd::AsFd;

use aurea_drm::{DrmFramebufferId, DrmPlaneId};
use drm::control::property::Handle as PropertyHandle;

use crate::{
    KmsFrameError, KmsGenerationAuthority, KmsGenerationError, KmsKernelEvent, KmsOutputLifecycle,
    KmsPendingSubmission, KmsPresentation, KmsSubmissionToken, KmsSubmissionTokenAllocator,
    KmsSubmissionTokenExhausted, KmsTokenPageFlipCompletion, KmsTokenPageFlipRouter,
    KmsTokenRouteError, KmsAtomicRequestBindingError, ValidatedAtomicRequest,
    submit_atomic_request_with_token,
};

/// Errors returned by the token-based presentation coordinator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KmsPresentationError {
    OutputAlreadyRegistered { output_id: u128 },
    DuplicateOutputInBatch { output_id: u128 },
    UnknownOutput { output_id: u128 },
    OutputGenerationMismatch { expected: u64, actual: u64 },
    CrtcMismatch { expected: u32, actual: u32 },
    Frame(KmsFrameError),
    TokenRoute(KmsTokenRouteError),
    Generation(KmsGenerationError),
    TokenExhausted,
    AtomicBinding(KmsAtomicRequestBindingError),
    Commit(String),
}

/// One logical output's framebuffer lifecycle and exact pending token.
#[derive(Debug, Clone, PartialEq, Eq)]
struct OutputPresentation {
    generation: u64,
    crtc_id: u32,
    lifecycle: KmsOutputLifecycle,
    pending_token: Option<KmsSubmissionToken>,
}

/// Coordinates atomic submissions using exact kernel tokens and active
/// device/output generations. All methods are intended for the Display owner
/// thread; no state is shared across concurrent dispatchers.
#[derive(Debug, Default)]
pub(crate) struct KmsPresentationCoordinator {
    outputs: HashMap<u128, OutputPresentation>,
    tokens: KmsTokenPageFlipRouter,
    token_allocator: KmsSubmissionTokenAllocator,
}

impl KmsPresentationCoordinator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an output only when its generation tuple is active.
    pub fn register_output(
        &mut self,
        output_id: u128,
        output_generation: u64,
        crtc_id: u32,
        initial_framebuffer: Option<DrmFramebufferId>,
        generations: &KmsGenerationAuthority,
    ) -> Result<(), KmsPresentationError> {
        if self.outputs.contains_key(&output_id) {
            return Err(KmsPresentationError::OutputAlreadyRegistered { output_id });
        }
        let active =
            generations
                .active_output(output_id)
                .ok_or(KmsPresentationError::Generation(
                    KmsGenerationError::UnknownOutput { output_id },
                ))?;
        if active.generation != output_generation {
            return Err(KmsPresentationError::OutputGenerationMismatch {
                expected: active.generation,
                actual: output_generation,
            });
        }
        if active.crtc_id != crtc_id {
            return Err(KmsPresentationError::CrtcMismatch {
                expected: active.crtc_id,
                actual: crtc_id,
            });
        }
        self.outputs.insert(
            output_id,
            OutputPresentation {
                generation: output_generation,
                crtc_id,
                lifecycle: KmsOutputLifecycle::new(initial_framebuffer),
                pending_token: None,
            },
        );
        Ok(())
    }

    /// Registers a complete batch of previously inactive outputs.
    /// All identities and generation tuples are validated before the
    /// presentation map is mutated.
    /// Preflights output identities before Display allocates their active
    /// generation records. This does not mutate KMS or generation state.
    pub fn validate_output_slots_batch(
        &self,
        outputs: &[(u128, u32)],
        generations: &KmsGenerationAuthority,
    ) -> Result<(), KmsPresentationError> {
        let mut seen = HashSet::with_capacity(outputs.len());
        for (output_id, _) in outputs.iter().copied() {
            if output_id == 0 || !seen.insert(output_id) {
                return Err(KmsPresentationError::DuplicateOutputInBatch { output_id });
            }
            if self.outputs.contains_key(&output_id) {
                return Err(KmsPresentationError::OutputAlreadyRegistered { output_id });
            }
            if generations.active_output(output_id).is_some() {
                return Err(KmsPresentationError::OutputAlreadyRegistered { output_id });
            }
        }
        Ok(())
    }

    /// Validates a complete batch without changing presentation state.
    pub fn validate_outputs_batch(
        &self,
        outputs: &[(u128, u64, u32)],
        generations: &KmsGenerationAuthority,
    ) -> Result<(), KmsPresentationError> {
        let mut seen = HashSet::with_capacity(outputs.len());
        for (output_id, output_generation, crtc_id) in outputs.iter().copied() {
            if !seen.insert(output_id) {
                return Err(KmsPresentationError::DuplicateOutputInBatch { output_id });
            }
            if self.outputs.contains_key(&output_id) {
                return Err(KmsPresentationError::OutputAlreadyRegistered { output_id });
            }
            let active =
                generations
                    .active_output(output_id)
                    .ok_or(KmsPresentationError::Generation(
                        KmsGenerationError::UnknownOutput { output_id },
                    ))?;
            if active.generation != output_generation {
                return Err(KmsPresentationError::OutputGenerationMismatch {
                    expected: active.generation,
                    actual: output_generation,
                });
            }
            if active.crtc_id != crtc_id {
                return Err(KmsPresentationError::CrtcMismatch {
                    expected: active.crtc_id,
                    actual: crtc_id,
                });
            }
        }
        Ok(())
    }

    /// Registers a complete batch of previously inactive outputs.
    /// All identities and generation tuples are validated before the
    /// presentation map is mutated.
    pub fn register_outputs_batch(
        &mut self,
        outputs: &[(u128, u64, u32)],
        generations: &KmsGenerationAuthority,
    ) -> Result<(), KmsPresentationError> {
        self.validate_outputs_batch(outputs, generations)?;

        // All fallible validation is complete. Insertions below are the
        // single serialized owner-thread commit for this presentation batch.
        for (output_id, output_generation, crtc_id) in outputs.iter().copied() {
            self.outputs.insert(
                output_id,
                OutputPresentation {
                    generation: output_generation,
                    crtc_id,
                    lifecycle: KmsOutputLifecycle::new(None),
                    pending_token: None,
                },
            );
        }
        Ok(())
    }

    /// Rolls back only newly registered outputs that have never entered
    /// presentation: no pending token and no current scanout framebuffer.
    pub fn rollback_unpresented_outputs_batch(
        &mut self,
        outputs: &[(u128, u64)],
    ) -> Result<(), KmsPresentationError> {
        let mut seen = HashSet::with_capacity(outputs.len());
        for (output_id, generation) in outputs.iter().copied() {
            if !seen.insert(output_id) {
                return Err(KmsPresentationError::DuplicateOutputInBatch { output_id });
            }
            let output = self
                .outputs
                .get(&output_id)
                .ok_or(KmsPresentationError::UnknownOutput { output_id })?;
            if output.generation != generation {
                return Err(KmsPresentationError::OutputGenerationMismatch {
                    expected: output.generation,
                    actual: generation,
                });
            }
            if output.pending_token.is_some()
                || output.lifecycle.pending().is_some()
                || output.lifecycle.current_framebuffer().is_some()
                || output.lifecycle.is_disconnected()
            {
                return Err(KmsPresentationError::Frame(
                    KmsFrameError::FrameAlreadyPending,
                ));
            }
        }
        for (output_id, _) in outputs.iter().copied() {
            self.outputs.remove(&output_id);
        }
        Ok(())
    }

    /// Reserves lifecycle/token ownership, then submits the exact validated
    /// atomic request with the token echoed by the kernel on completion.
    ///
    /// The router reservation is installed before ioctl so there is no
    /// post-acceptance allocation/admission failure window. It is cancelled
    /// only when ioctl explicitly rejects the request. Event dispatch is
    /// serialized on this coordinator's owner thread.
    pub fn submit_frame<D: AsFd>(
        &mut self,
        device: &D,
        generations: &KmsGenerationAuthority,
        device_generation: u64,
        output_id: u128,
        output_generation: u64,
        plane: DrmPlaneId,
        framebuffer_property: PropertyHandle,
        framebuffer: DrmFramebufferId,
        request: ValidatedAtomicRequest,
    ) -> Result<KmsPendingSubmission, KmsPresentationError> {
        request
            .validate_single_scanout_binding(plane, framebuffer_property, framebuffer)
            .map_err(KmsPresentationError::AtomicBinding)?;

        let output = self
            .outputs
            .get_mut(&output_id)
            .ok_or(KmsPresentationError::UnknownOutput { output_id })?;
        if output.generation != output_generation {
            return Err(KmsPresentationError::OutputGenerationMismatch {
                expected: output.generation,
                actual: output_generation,
            });
        }
        if output.pending_token.is_some() {
            return Err(KmsPresentationError::Frame(
                KmsFrameError::FrameAlreadyPending,
            ));
        }

        let token = self
            .token_allocator
            .allocate()
            .map_err(|_: KmsSubmissionTokenExhausted| KmsPresentationError::TokenExhausted)?;
        let frame = output
            .lifecycle
            .frame_accepted(framebuffer)
            .map_err(KmsPresentationError::Frame)?;
        let submission = KmsPendingSubmission {
            token,
            device_generation,
            output_id,
            output_generation,
            crtc_id: output.crtc_id,
            submission_sequence: frame.sequence(),
        };

        if let Err(error) = generations.validate_submission(&submission) {
            let _ = output.lifecycle.cancel_pending(frame.sequence());
            return Err(KmsPresentationError::Generation(error));
        }

        if let Err(error) = self.tokens.register_submission(submission) {
            let _ = output.lifecycle.cancel_pending(frame.sequence());
            return Err(KmsPresentationError::TokenRoute(error));
        }
        output.pending_token = Some(token);

        if let Err(error) = submit_atomic_request_with_token(device, request, token) {
            let _ = self.tokens.cancel_submission(token, output.crtc_id);
            let _ = output.lifecycle.cancel_pending(frame.sequence());
            output.pending_token = None;
            return Err(KmsPresentationError::Commit(error));
        }

        Ok(submission)
    }

    /// Applies a kernel event only after checking output lifecycle consistency
    /// and the complete active generation tuple. Invalid events leave the
    /// token and framebuffer reservation untouched.
    pub fn page_flip_completed(
        &mut self,
        event: KmsKernelEvent,
        generations: &KmsGenerationAuthority,
    ) -> Result<Option<(KmsTokenPageFlipCompletion, KmsPresentation)>, KmsPresentationError> {
        let KmsKernelEvent::PageFlip {
            user_data, crtc_id, ..
        } = &event
        else {
            return Ok(None);
        };
        let token = KmsSubmissionToken::from_kernel_user_data(*user_data).ok_or(
            KmsPresentationError::TokenRoute(KmsTokenRouteError::ZeroToken),
        )?;
        let pending = self
            .tokens
            .pending(token)
            .ok_or(KmsPresentationError::TokenRoute(
                KmsTokenRouteError::UnknownToken,
            ))?;
        if pending.crtc_id != *crtc_id {
            return Err(KmsPresentationError::TokenRoute(
                KmsTokenRouteError::CrtcMismatch {
                    expected: pending.crtc_id,
                    actual: *crtc_id,
                },
            ));
        }
        let output =
            self.outputs
                .get(&pending.output_id)
                .ok_or(KmsPresentationError::UnknownOutput {
                    output_id: pending.output_id,
                })?;
        if output.generation != pending.output_generation {
            return Err(KmsPresentationError::OutputGenerationMismatch {
                expected: output.generation,
                actual: pending.output_generation,
            });
        }
        if output.crtc_id != pending.crtc_id {
            return Err(KmsPresentationError::CrtcMismatch {
                expected: output.crtc_id,
                actual: pending.crtc_id,
            });
        }
        if output.pending_token != Some(token)
            || output.lifecycle.pending().map(|frame| frame.sequence())
                != Some(pending.submission_sequence)
        {
            return Err(KmsPresentationError::Frame(
                KmsFrameError::UnexpectedSequence,
            ));
        }

        let completion = self
            .tokens
            .route_validated(event, generations)
            .map_err(KmsPresentationError::TokenRoute)?
            .ok_or(KmsPresentationError::TokenRoute(
                KmsTokenRouteError::NotPageFlip,
            ))?;
        let output = self.outputs.get_mut(&pending.output_id).ok_or(
            KmsPresentationError::UnknownOutput {
                output_id: pending.output_id,
            },
        )?;
        let presentation = output
            .lifecycle
            .page_flip_completed(completion.submission.submission_sequence)
            .map_err(KmsPresentationError::Frame)?;
        output.pending_token = None;
        Ok(Some((completion, presentation)))
    }

    /// Removes an output only after scanout disable has been confirmed by the
    /// caller. This is a teardown boundary, never a substitute for flip event
    /// completion during normal presentation.
    pub fn disconnect_after_scanout_disabled(
        &mut self,
        output_id: u128,
        output_generation: u64,
        generations: &KmsGenerationAuthority,
    ) -> Result<Vec<DrmFramebufferId>, KmsPresentationError> {
        let output = self
            .outputs
            .get(&output_id)
            .ok_or(KmsPresentationError::UnknownOutput { output_id })?;
        if output.generation != output_generation {
            return Err(KmsPresentationError::OutputGenerationMismatch {
                expected: output.generation,
                actual: output_generation,
            });
        }
        if let Some(token) = output.pending_token {
            let pending = self
                .tokens
                .pending(token)
                .ok_or(KmsPresentationError::TokenRoute(
                    KmsTokenRouteError::UnknownToken,
                ))?;
            generations
                .validate_submission(&pending)
                .map_err(KmsPresentationError::Generation)?;
        }
        if let Some(token) = output.pending_token {
            self.tokens
                .cancel_submission(token, output.crtc_id)
                .map_err(KmsPresentationError::TokenRoute)?;
        }
        let mut output = self
            .outputs
            .remove(&output_id)
            .ok_or(KmsPresentationError::UnknownOutput { output_id })?;
        output.pending_token = None;
        Ok(output.lifecycle.disconnect_after_scanout_disabled())
    }

    pub fn pending_count(&self) -> usize {
        self.tokens.pending_count()
    }

    pub fn registered_output_count(&self) -> usize {
        self.outputs.len()
    }
}
