// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Token- and generation-correlated KMS presentation coordination.

use std::collections::{HashMap, HashSet};
use std::os::fd::AsFd;

use aurea_drm::{DrmFramebufferId, DrmPlaneId};
use drm::control::property::Handle as PropertyHandle;

#[path = "target_state.rs"]
mod target_state;

use target_state::KmsTargetPresentationRegistry;

use crate::{
    KmsAtomicRequestBindingError, KmsFrameError, KmsGenerationAuthority, KmsGenerationError,
    KmsKernelEvent, KmsPendingSubmission, KmsPresentation,
    KmsPresentationTargetId, KmsSubmissionToken, KmsSubmissionTokenAllocator, KmsSubmissionTokenExhausted,
    KmsTokenPageFlipCompletion, KmsTokenPageFlipRouter, KmsTokenRouteError,
    KmsMultiCrtcPageFlipProgress, KmsMultiCrtcPageFlipRouter, KmsMultiCrtcRouteError,
    ValidatedAtomicRequest, submit_atomic_request_with_token,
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
    MultiCrtcRoute(KmsMultiCrtcRouteError),
}

/// Result of dispatching one DRM page-flip event to its owning router.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KmsPageFlipDispatch {
    SingleCrtc(KmsTokenPageFlipCompletion, KmsPresentation),
    MultiCrtc(KmsMultiCrtcPageFlipProgress, KmsPresentation),
}

/// One physical CRTC's frame reservation inside a multi-CRTC atomic commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsFrameBatchEntry {
    pub output_id: u128,
    pub output_generation: u64,
    pub plane: DrmPlaneId,
    pub framebuffer_property: PropertyHandle,
    pub framebuffer: DrmFramebufferId,
}

/// One logical output's binding to a physical presentation target.
#[derive(Debug, Clone, PartialEq, Eq)]
struct OutputPresentation {
    generation: u64,
    presentation_target: KmsPresentationTargetId,
    presentation_target_generation: u64,
    crtc_id: u32,
}

/// Coordinates atomic submissions using exact kernel tokens and active
/// device/output generations. All methods are intended for the Display owner
/// thread; no state is shared across concurrent dispatchers.
#[derive(Debug, Default)]
pub(crate) struct KmsPresentationCoordinator {
    outputs: HashMap<u128, OutputPresentation>,
    targets: KmsTargetPresentationRegistry,
    tokens: KmsTokenPageFlipRouter,
    multi_crtc_tokens: KmsMultiCrtcPageFlipRouter,
    token_allocator: KmsSubmissionTokenAllocator,
}

fn rollback_frame_batch(
    outputs: &mut HashMap<u128, OutputPresentation>,
    targets: &mut KmsTargetPresentationRegistry,
    submissions: &[KmsPendingSubmission],
) {
    for submission in submissions {
        if let Some(output) = outputs.get(&submission.output_id) {
            if let Some(target) = targets.get_mut(output.presentation_target) {
                let _ = target.lifecycle.cancel_pending(submission.submission_sequence);
                if target.pending_token == Some(submission.token) {
                    target.pending_token = None;
                }
            }
        }
    }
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
        presentation_target: KmsPresentationTargetId,
        presentation_target_generation: u64,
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
        let active_target = generations.active_presentation_target(presentation_target)
            .ok_or(KmsPresentationError::Generation(KmsGenerationError::PresentationTargetNotActive {
                target_id: presentation_target.raw(),
            }))?;
        if active_target.generation != presentation_target_generation {
            return Err(KmsPresentationError::Generation(KmsGenerationError::PresentationTargetGenerationMismatch {
                target_id: presentation_target.raw(),
                expected: active_target.generation,
                actual: presentation_target_generation,
            }));
        }
        if active_target.crtc_id != crtc_id {
            return Err(KmsPresentationError::CrtcMismatch {
                expected: active_target.crtc_id,
                actual: crtc_id,
            });
        }
        self.targets.register(presentation_target, presentation_target_generation, crtc_id, initial_framebuffer)
            .map_err(KmsPresentationError::Frame)?;
        self.outputs.insert(
            output_id,
            OutputPresentation {
                generation: output_generation,
                presentation_target,
                presentation_target_generation,
                crtc_id,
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
        outputs: &[(u128, u64, KmsPresentationTargetId, u64, u32)],
        generations: &KmsGenerationAuthority,
    ) -> Result<(), KmsPresentationError> {
        let mut seen = HashSet::with_capacity(outputs.len());
        for (output_id, output_generation, presentation_target, presentation_target_generation, crtc_id) in outputs.iter().copied() {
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
            let active_target = generations.active_presentation_target(presentation_target)
                .ok_or(KmsPresentationError::Generation(KmsGenerationError::PresentationTargetNotActive {
                    target_id: presentation_target.raw(),
                }))?;
            if active_target.generation != presentation_target_generation {
                return Err(KmsPresentationError::Generation(KmsGenerationError::PresentationTargetGenerationMismatch {
                    target_id: presentation_target.raw(),
                    expected: active_target.generation,
                    actual: presentation_target_generation,
                }));
            }
            if active_target.crtc_id != crtc_id {
                return Err(KmsPresentationError::CrtcMismatch {
                    expected: active_target.crtc_id,
                    actual: crtc_id,
                });
            }
            self.targets
                .validate_registration(presentation_target, presentation_target_generation, crtc_id, None)
                .map_err(KmsPresentationError::Frame)?;
        }
        Ok(())
    }

    /// Registers a complete batch of previously inactive outputs.
    /// All identities and generation tuples are validated before the
    /// presentation map is mutated.
    pub fn register_outputs_batch(
        &mut self,
        outputs: &[(u128, u64, KmsPresentationTargetId, u64, u32)],
        generations: &KmsGenerationAuthority,
    ) -> Result<(), KmsPresentationError> {
        self.validate_outputs_batch(outputs, generations)?;

        // All fallible validation is complete. Insertions below are the
        // single serialized owner-thread commit for this presentation batch.
        for (output_id, output_generation, presentation_target, presentation_target_generation, crtc_id) in outputs.iter().copied() {
            self.targets.register(presentation_target, presentation_target_generation, crtc_id, None)
                .map_err(KmsPresentationError::Frame)?;
            self.outputs.insert(
                output_id,
                OutputPresentation {
                    generation: output_generation,
                    presentation_target,
                    presentation_target_generation,
                    crtc_id,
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
            let target = self.targets.get(output.presentation_target)
                .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
            if target.pending_token.is_some()
                || target.lifecycle.pending().is_some()
                || target.lifecycle.current_framebuffer().is_some()
                || target.lifecycle.is_disconnected()
            {
                return Err(KmsPresentationError::Frame(
                    KmsFrameError::FrameAlreadyPending,
                ));
            }
        }
        for (output_id, _) in outputs.iter().copied() {
            if let Some(output) = self.outputs.remove(&output_id) {
                let target_still_bound = self.outputs.values().any(|entry| entry.presentation_target == output.presentation_target);
                if !target_still_bound {
                    self.targets.remove(output.presentation_target);
                }
            }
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
            .get(&output_id)
            .ok_or(KmsPresentationError::UnknownOutput { output_id })?;
        if output.generation != output_generation {
            return Err(KmsPresentationError::OutputGenerationMismatch {
                expected: output.generation,
                actual: output_generation,
            });
        }
        if self.targets.get(output.presentation_target)
            .and_then(|target| target.pending_token).is_some() {
            return Err(KmsPresentationError::Frame(
                KmsFrameError::FrameAlreadyPending,
            ));
        }

        let token = self
            .token_allocator
            .allocate()
            .map_err(|_: KmsSubmissionTokenExhausted| KmsPresentationError::TokenExhausted)?;
        let target = self.targets.get_mut(output.presentation_target)
            .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
        let frame = target.lifecycle.frame_accepted(framebuffer)
            .map_err(KmsPresentationError::Frame)?;
        let submission = KmsPendingSubmission {
            token,
            device_generation,
            output_id,
            output_generation,
            presentation_target: output.presentation_target,
            presentation_target_generation: output.presentation_target_generation,
            crtc_id: output.crtc_id,
            submission_sequence: frame.sequence(),
        };

        if let Err(error) = generations.validate_submission(&submission) {
            let _ = target.lifecycle.cancel_pending(frame.sequence());
            return Err(KmsPresentationError::Generation(error));
        }

        if let Err(error) = self.tokens.register_submission(submission) {
            let _ = target.lifecycle.cancel_pending(frame.sequence());
            return Err(KmsPresentationError::TokenRoute(error));
        }
        target.pending_token = Some(token);

        if let Err(error) = submit_atomic_request_with_token(device, request, token) {
            let _ = self.tokens.cancel_submission(token, output.crtc_id);
            let _ = target.lifecycle.cancel_pending(frame.sequence());
            target.pending_token = None;
            return Err(KmsPresentationError::Commit(error));
        }

        Ok(submission)
    }

    /// Prepares one shared-token reservation spanning distinct physical CRTCs.
    ///
    /// This operation reserves output lifecycles and the multi-CRTC event route,
    /// but deliberately does not submit the atomic ioctl. The caller must submit
    /// the exact validated request with the returned token, or retain the
    /// reservation until device event-stream teardown if submission outcome is
    /// uncertain.
    pub fn reserve_frame_batch(
        &mut self,
        generations: &KmsGenerationAuthority,
        device_generation: u64,
        entries: &[KmsFrameBatchEntry],
        request: &ValidatedAtomicRequest,
    ) -> Result<(KmsSubmissionToken, Vec<KmsPendingSubmission>), KmsPresentationError> {
        if entries.is_empty() {
            return Err(KmsPresentationError::MultiCrtcRoute(
                KmsMultiCrtcRouteError::EmptySubmission,
            ));
        }
        let active_device_generation = generations.active_device_generation().ok_or(
            KmsPresentationError::Generation(KmsGenerationError::DeviceNotActive),
        )?;
        if active_device_generation != device_generation {
            return Err(KmsPresentationError::Generation(
                KmsGenerationError::DeviceGenerationMismatch {
                    expected: active_device_generation,
                    actual: device_generation,
                },
            ));
        }

        let mut seen_outputs = HashSet::with_capacity(entries.len());
        let mut seen_crtcs = HashSet::with_capacity(entries.len());
        let mut seen_planes = HashSet::with_capacity(entries.len());
        for entry in entries {
            if !seen_outputs.insert(entry.output_id) {
                return Err(KmsPresentationError::DuplicateOutputInBatch {
                    output_id: entry.output_id,
                });
            }
            let output = self.outputs.get(&entry.output_id).ok_or(
                KmsPresentationError::UnknownOutput {
                    output_id: entry.output_id,
                },
            )?;
            if output.generation != entry.output_generation {
                return Err(KmsPresentationError::OutputGenerationMismatch {
                    expected: output.generation,
                    actual: entry.output_generation,
                });
            }
            if !seen_crtcs.insert(output.crtc_id) {
                return Err(KmsPresentationError::MultiCrtcRoute(
                    KmsMultiCrtcRouteError::DuplicateCrtc {
                        crtc_id: output.crtc_id,
                    },
                ));
            }
            if !seen_planes.insert(entry.plane) {
                return Err(KmsPresentationError::AtomicBinding(
                    KmsAtomicRequestBindingError::ScanoutFramebufferIdentityMismatch,
                ));
            }
            if self.targets.get(output.presentation_target)
                .and_then(|target| target.pending_token).is_some()
            {
                return Err(KmsPresentationError::Frame(
                    KmsFrameError::FrameAlreadyPending,
                ));
            }
            self.targets.get(output.presentation_target)
                .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?
                .lifecycle.validate_frame_acceptance()
                .map_err(KmsPresentationError::Frame)?;
            request
                .validate_single_scanout_binding(
                    entry.plane,
                    entry.framebuffer_property,
                    entry.framebuffer,
                )
                .map_err(KmsPresentationError::AtomicBinding)?;

            let active = generations.active_output(entry.output_id).ok_or(
                KmsPresentationError::Generation(KmsGenerationError::UnknownOutput {
                    output_id: entry.output_id,
                }),
            )?;
            if active.generation != entry.output_generation {
                return Err(KmsPresentationError::OutputGenerationMismatch {
                    expected: active.generation,
                    actual: entry.output_generation,
                });
            }
            if active.crtc_id != output.crtc_id {
                return Err(KmsPresentationError::CrtcMismatch {
                    expected: active.crtc_id,
                    actual: output.crtc_id,
                });
            }
        }

        let token = self.token_allocator.allocate()
            .map_err(|_: KmsSubmissionTokenExhausted| KmsPresentationError::TokenExhausted)?;
        let mut submissions = Vec::with_capacity(entries.len());
        for entry in entries {
            let (frame_result, crtc_id) = {
                let output = self.outputs.get_mut(&entry.output_id)
                    .ok_or(KmsPresentationError::UnknownOutput {
                        output_id: entry.output_id,
                    })?;
                (
                    self.targets.get_mut(output.presentation_target)
                        .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?
                        .lifecycle.frame_accepted(entry.framebuffer),
                    output.crtc_id,
                )
            };
            let frame = match frame_result {
                Ok(frame) => frame,
                Err(error) => {
                    rollback_frame_batch(&mut self.outputs, &mut self.targets, &submissions);
                    return Err(KmsPresentationError::Frame(error));
                }
            };
            submissions.push(KmsPendingSubmission {
                token,
                device_generation,
                output_id: entry.output_id,
                output_generation: entry.output_generation,
                presentation_target: self.outputs[&entry.output_id].presentation_target,
                presentation_target_generation: self.outputs[&entry.output_id].presentation_target_generation,
                crtc_id,
                submission_sequence: frame.sequence(),
            });
        }

        if let Some(error) = submissions.iter()
            .find_map(|submission| generations.validate_submission(submission).err())
        {
            rollback_frame_batch(&mut self.outputs, &mut self.targets, &submissions);
            return Err(KmsPresentationError::Generation(error));
        }
        if let Err(error) = self.multi_crtc_tokens.register_transaction(&submissions, generations) {
            rollback_frame_batch(&mut self.outputs, &mut self.targets, &submissions);
            return Err(KmsPresentationError::MultiCrtcRoute(error));
        }
        for submission in &submissions {
            if let Some(target) = self.targets.get_mut(submission.presentation_target) {
                target.pending_token = Some(token);
            }
        }
        Ok((token, submissions))
    }

    /// Cancels a batch only while it is known not to have been submitted.
    ///
    /// This releases the in-memory CRTC reservations and rolls back each
    /// target's pending frame. It must never be used after an ioctl attempt
    /// whose acceptance is uncertain.
    pub fn cancel_reserved_frame_batch(
        &mut self,
        token: KmsSubmissionToken,
    ) -> Result<usize, KmsPresentationError> {
        let submissions = self.multi_crtc_tokens
            .cancel_unsubmitted_transaction(token)
            .map_err(KmsPresentationError::MultiCrtcRoute)?;
        let count = submissions.len();
        rollback_frame_batch(&mut self.outputs, &mut self.targets, &submissions);
        Ok(count)
    }

    /// Submits a previously reserved batch with its one shared kernel token.
    ///
    /// An ioctl rejection cancels only the in-memory reservation because the
    /// kernel did not accept the commit. Successful submission keeps every
    /// lifecycle and CRTC route pending until its matching completion arrives.
    pub fn submit_reserved_frame_batch<D: AsFd>(
        &mut self,
        device: &D,
        token: KmsSubmissionToken,
        request: ValidatedAtomicRequest,
    ) -> Result<(), KmsPresentationError> {
        if !self.multi_crtc_tokens.is_reserved_unsubmitted(token) {
            return Err(KmsPresentationError::MultiCrtcRoute(
                KmsMultiCrtcRouteError::UnknownToken,
            ));
        }
        if let Err(error) = submit_atomic_request_with_token(device, request, token) {
            let submissions = self.multi_crtc_tokens
                .cancel_unsubmitted_transaction(token)
                .map_err(KmsPresentationError::MultiCrtcRoute)?;
            rollback_frame_batch(&mut self.outputs, &mut self.targets, &submissions);
            return Err(KmsPresentationError::Commit(error));
        }
        self.multi_crtc_tokens.mark_submitted(token)
            .map_err(KmsPresentationError::MultiCrtcRoute)?;
        Ok(())
    }

    /// Routes one exact per-CRTC completion and advances only its output
    /// lifecycle. The aggregate router retains the transaction until all
    /// expected CRTC events have arrived.
    pub fn multi_crtc_page_flip_completed(
        &mut self,
        event: KmsKernelEvent,
        generations: &KmsGenerationAuthority,
    ) -> Result<Option<(KmsMultiCrtcPageFlipProgress, KmsPresentation)>, KmsPresentationError> {
        let KmsKernelEvent::PageFlip { user_data, crtc_id, .. } = &event else {
            return Ok(None);
        };
        let token = KmsSubmissionToken::from_kernel_user_data(*user_data).ok_or(
            KmsPresentationError::MultiCrtcRoute(KmsMultiCrtcRouteError::ZeroToken),
        )?;
        let output_id = self.outputs.iter().find_map(|(output_id, output)| {
            (output.crtc_id == *crtc_id
                && self.targets.get(output.presentation_target)
                    .and_then(|target| target.pending_token) == Some(token))
                .then_some(*output_id)
        }).ok_or(KmsPresentationError::MultiCrtcRoute(
            KmsMultiCrtcRouteError::UnexpectedCrtc { crtc_id: *crtc_id },
        ))?;
        let output = self.outputs.get(&output_id).ok_or(
            KmsPresentationError::UnknownOutput { output_id },
        )?;
        let target = self.targets.get(output.presentation_target).ok_or(
            KmsPresentationError::Frame(KmsFrameError::NoFramePending),
        )?;
        let pending = target.lifecycle.pending().ok_or(
            KmsPresentationError::Frame(KmsFrameError::NoFramePending),
        )?;
        let submission = KmsPendingSubmission {
            token,
            device_generation: generations.active_device_generation().ok_or(
                KmsPresentationError::Generation(KmsGenerationError::DeviceNotActive),
            )?,
            output_id,
            output_generation: output.generation,
            presentation_target: output.presentation_target,
            presentation_target_generation: output.presentation_target_generation,
            crtc_id: output.crtc_id,
            submission_sequence: pending.sequence(),
        };
        generations.validate_submission(&submission)
            .map_err(KmsPresentationError::Generation)?;

        let progress = self.multi_crtc_tokens.route_validated(event, generations)
            .map_err(KmsPresentationError::MultiCrtcRoute)?
            .ok_or(KmsPresentationError::MultiCrtcRoute(
                KmsMultiCrtcRouteError::UnexpectedCrtc { crtc_id: *crtc_id },
            ))?;
        let output = self.outputs.get_mut(&output_id).ok_or(
            KmsPresentationError::UnknownOutput { output_id },
        )?;
        let target = self.targets.get_mut(output.presentation_target).ok_or(
            KmsPresentationError::Frame(KmsFrameError::NoFramePending),
        )?;
        let presentation = target.lifecycle
            .page_flip_completed(progress.completion.submission.submission_sequence)
            .map_err(KmsPresentationError::Frame)?;
        target.pending_token = None;
        Ok(Some((progress, presentation)))
    }

    /// Dispatches a page-flip event using the exact token's owning router.
    /// The event is never probed against one router and then replayed to another.
    pub fn dispatch_page_flip_completed(
        &mut self,
        event: KmsKernelEvent,
        generations: &KmsGenerationAuthority,
    ) -> Result<Option<KmsPageFlipDispatch>, KmsPresentationError> {
        let KmsKernelEvent::PageFlip { user_data, .. } = &event else {
            return Ok(None);
        };
        let token = KmsSubmissionToken::from_kernel_user_data(*user_data).ok_or(
            KmsPresentationError::TokenRoute(KmsTokenRouteError::ZeroToken),
        )?;
        if self.multi_crtc_tokens.contains_token(token) {
            return self.multi_crtc_page_flip_completed(event, generations)
                .map(|completion| completion.map(|(progress, presentation)| {
                    KmsPageFlipDispatch::MultiCrtc(progress, presentation)
                }));
        }
        self.page_flip_completed(event, generations)
            .map(|completion| completion.map(|(completion, presentation)| {
                KmsPageFlipDispatch::SingleCrtc(completion, presentation)
            }))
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
        if self.targets.get(output.presentation_target)
                .and_then(|target| target.pending_token) != Some(token)
            || self.targets.get(output.presentation_target)
                .and_then(|target| target.lifecycle.pending()).map(|frame| frame.sequence())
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
        let target = self.targets.get_mut(output.presentation_target).ok_or(
            KmsPresentationError::Frame(KmsFrameError::NoFramePending),
        )?;
        let presentation = target.lifecycle
            .page_flip_completed(completion.submission.submission_sequence)
            .map_err(KmsPresentationError::Frame)?;
        target.pending_token = None;
        Ok(Some((completion, presentation)))
    }

    /// Drops multi-CRTC event routes only after the caller has permanently
    /// detached and quiesced this device's event stream.
    ///
    /// Frame lifecycle reservations and framebuffer ownership are deliberately
    /// retained. Each target must still pass through the normal confirmed
    /// scanout-disable path before its resources can be retired.
    pub fn cancel_multi_crtc_routes_after_event_stream_teardown(
        &mut self,
    ) -> Result<usize, KmsPresentationError> {
        let submissions = self.multi_crtc_tokens.pending_submissions();

        // Validate every target before mutating either router or lifecycle.
        for submission in &submissions {
            let output = self.outputs.get(&submission.output_id).ok_or(
                KmsPresentationError::UnknownOutput { output_id: submission.output_id },
            )?;
            if output.generation != submission.output_generation
                || output.presentation_target != submission.presentation_target
                || output.presentation_target_generation != submission.presentation_target_generation
                || output.crtc_id != submission.crtc_id
            {
                return Err(KmsPresentationError::Frame(KmsFrameError::UnexpectedSequence));
            }
            let target = self.targets.get(submission.presentation_target).ok_or(
                KmsPresentationError::Frame(KmsFrameError::NoFramePending),
            )?;
            let crtc_completed = self.multi_crtc_tokens
                .is_crtc_completed(submission.token, submission.crtc_id);
            if crtc_completed {
                if target.pending_token.is_some() || target.lifecycle.pending().is_some() {
                    return Err(KmsPresentationError::Frame(KmsFrameError::UnexpectedSequence));
                }
            } else if target.pending_token != Some(submission.token)
                || target.lifecycle.pending().map(|frame| frame.sequence())
                    != Some(submission.submission_sequence)
            {
                return Err(KmsPresentationError::Frame(KmsFrameError::UnexpectedSequence));
            }
        }

        let drained = self.multi_crtc_tokens.cancel_all_after_event_stream_teardown();
        for submission in &drained {
            if let Some(target) = self.targets.get_mut(submission.presentation_target) {
                target.pending_token = None;
            }
        }
        Ok(drained.len())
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
        let target_id = output.presentation_target;
        if self.outputs.iter().any(|(id, entry)| {
            *id != output_id && entry.presentation_target == target_id
        }) {
            return Err(KmsPresentationError::Frame(KmsFrameError::FrameAlreadyPending));
        }
        // A multi-CRTC transaction keeps every member CRTC reserved until
        // the final event, even when this output's own flip has completed.
        if self.multi_crtc_tokens.is_crtc_pending(output.crtc_id) {
            return Err(KmsPresentationError::Frame(KmsFrameError::FrameAlreadyPending));
        }
        let pending_token = self.targets.get(target_id)
            .and_then(|target| target.pending_token);
        if let Some(token) = pending_token {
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
        if let Some(token) = pending_token {
            self.tokens
                .cancel_submission(token, output.crtc_id)
                .map_err(KmsPresentationError::TokenRoute)?;
        }
        self.outputs
            .remove(&output_id)
            .ok_or(KmsPresentationError::UnknownOutput { output_id })?;
        let mut target = self.targets.remove(target_id).ok_or(
            KmsPresentationError::Frame(KmsFrameError::NoFramePending),
        )?;
        Ok(target.lifecycle.disconnect_after_scanout_disabled())
    }

    /// Counts every outstanding physical-CRTC reservation, including
    /// members whose individual flip has completed but whose shared
    /// multi-CRTC transaction is still awaiting its remaining events.
    pub fn pending_count(&self) -> usize {
        self.tokens.pending_count() + self.multi_crtc_tokens.pending_crtc_count()
    }

    pub fn registered_output_count(&self) -> usize {
        self.outputs.len()
    }
}
