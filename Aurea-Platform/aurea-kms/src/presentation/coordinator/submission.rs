// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Token- and generation-correlated KMS presentation coordination.

//! submission operations for the KMS presentation coordinator.

use super::*;

impl KmsPresentationCoordinator {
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
        if self.event_stream_detached {
            return Err(KmsPresentationError::EventStreamAlreadyDetached);
        }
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
        if self.multi_crtc_tokens.is_crtc_pending(output.crtc_id) {
            return Err(KmsPresentationError::MultiCrtcRoute(
                KmsMultiCrtcRouteError::CrtcAlreadyPending {
                    crtc_id: output.crtc_id,
                },
            ));
        }
        if self
            .targets
            .get(output.presentation_target)
            .and_then(|target| target.pending_token)
            .is_some()
        {
            return Err(KmsPresentationError::Frame(
                KmsFrameError::FrameAlreadyPending,
            ));
        }

        let token = self
            .token_allocator
            .allocate()
            .map_err(|_: KmsSubmissionTokenExhausted| KmsPresentationError::TokenExhausted)?;
        let target = self
            .targets
            .get_mut(output.presentation_target)
            .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
        let frame = target
            .lifecycle
            .frame_accepted(framebuffer)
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

    pub fn reserve_frame_batch(
        &mut self,
        generations: &KmsGenerationAuthority,
        device_generation: u64,
        entries: &[KmsFrameBatchEntry],
        request: &ValidatedAtomicRequest,
    ) -> Result<(KmsSubmissionToken, Vec<KmsPendingSubmission>), KmsPresentationError> {
        if self.event_stream_detached {
            return Err(KmsPresentationError::EventStreamAlreadyDetached);
        }
        if entries.is_empty() {
            return Err(KmsPresentationError::MultiCrtcRoute(
                KmsMultiCrtcRouteError::EmptySubmission,
            ));
        }
        let active_device_generation =
            generations
                .active_device_generation()
                .ok_or(KmsPresentationError::Generation(
                    KmsGenerationError::DeviceNotActive,
                ))?;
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
            let output =
                self.outputs
                    .get(&entry.output_id)
                    .ok_or(KmsPresentationError::UnknownOutput {
                        output_id: entry.output_id,
                    })?;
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
            if self.multi_crtc_tokens.is_crtc_pending(output.crtc_id) {
                return Err(KmsPresentationError::MultiCrtcRoute(
                    KmsMultiCrtcRouteError::CrtcAlreadyPending {
                        crtc_id: output.crtc_id,
                    },
                ));
            }
            if !seen_planes.insert(entry.plane) {
                return Err(KmsPresentationError::AtomicBinding(
                    KmsAtomicRequestBindingError::ScanoutFramebufferIdentityMismatch,
                ));
            }
            if self
                .targets
                .get(output.presentation_target)
                .and_then(|target| target.pending_token)
                .is_some()
            {
                return Err(KmsPresentationError::Frame(
                    KmsFrameError::FrameAlreadyPending,
                ));
            }
            self.targets
                .get(output.presentation_target)
                .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?
                .lifecycle
                .validate_frame_acceptance()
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

        let token = self
            .token_allocator
            .allocate()
            .map_err(|_: KmsSubmissionTokenExhausted| KmsPresentationError::TokenExhausted)?;
        let mut submissions = Vec::with_capacity(entries.len());
        for entry in entries {
            let (frame_result, crtc_id) = {
                let output = self.outputs.get_mut(&entry.output_id).ok_or(
                    KmsPresentationError::UnknownOutput {
                        output_id: entry.output_id,
                    },
                )?;
                (
                    self.targets
                        .get_mut(output.presentation_target)
                        .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?
                        .lifecycle
                        .frame_accepted(entry.framebuffer),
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
                presentation_target_generation: self.outputs[&entry.output_id]
                    .presentation_target_generation,
                crtc_id,
                submission_sequence: frame.sequence(),
            });
        }

        if let Some(error) = submissions
            .iter()
            .find_map(|submission| generations.validate_submission(submission).err())
        {
            rollback_frame_batch(&mut self.outputs, &mut self.targets, &submissions);
            return Err(KmsPresentationError::Generation(error));
        }
        if let Err(error) = self
            .multi_crtc_tokens
            .register_transaction(&submissions, generations)
        {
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

    pub fn cancel_reserved_frame_batch(
        &mut self,
        token: KmsSubmissionToken,
    ) -> Result<usize, KmsPresentationError> {
        let submissions = self
            .multi_crtc_tokens
            .cancel_unsubmitted_transaction(token)
            .map_err(KmsPresentationError::MultiCrtcRoute)?;
        let count = submissions.len();
        rollback_frame_batch(&mut self.outputs, &mut self.targets, &submissions);
        Ok(count)
    }

    pub fn submit_reserved_frame_batch<D: AsFd>(
        &mut self,
        device: &D,
        token: KmsSubmissionToken,
        request: ValidatedAtomicRequest,
    ) -> Result<(), KmsPresentationError> {
        if self.event_stream_detached {
            return Err(KmsPresentationError::EventStreamAlreadyDetached);
        }
        if !self.multi_crtc_tokens.is_reserved_unsubmitted(token) {
            return Err(KmsPresentationError::MultiCrtcRoute(
                KmsMultiCrtcRouteError::UnknownToken,
            ));
        }
        if let Err(error) = submit_atomic_request_with_token(device, request, token) {
            let submissions = self
                .multi_crtc_tokens
                .cancel_unsubmitted_transaction(token)
                .map_err(KmsPresentationError::MultiCrtcRoute)?;
            rollback_frame_batch(&mut self.outputs, &mut self.targets, &submissions);
            return Err(KmsPresentationError::Commit(error));
        }
        self.multi_crtc_tokens
            .mark_submitted(token)
            .map_err(KmsPresentationError::MultiCrtcRoute)?;
        Ok(())
    }
}
