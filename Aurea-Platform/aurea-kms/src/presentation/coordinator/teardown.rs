// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Token- and generation-correlated KMS presentation coordination.

//! teardown operations for the KMS presentation coordinator.

use super::*;

impl KmsPresentationCoordinator {
    pub fn cancel_multi_crtc_routes_after_event_stream_teardown(
        &mut self,
    ) -> Result<usize, KmsPresentationError> {
        let submissions = self.multi_crtc_tokens.pending_submissions();

        // Validate every target before mutating either router or lifecycle.
        for submission in &submissions {
            let output = self.outputs.get(&submission.output_id).ok_or(
                KmsPresentationError::UnknownOutput {
                    output_id: submission.output_id,
                },
            )?;
            if output.generation != submission.output_generation
                || output.presentation_target != submission.presentation_target
                || output.presentation_target_generation
                    != submission.presentation_target_generation
                || output.crtc_id != submission.crtc_id
            {
                return Err(KmsPresentationError::Frame(
                    KmsFrameError::UnexpectedSequence,
                ));
            }
            let target = self
                .targets
                .get(submission.presentation_target)
                .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
            let crtc_completed = self
                .multi_crtc_tokens
                .is_crtc_completed(submission.token, submission.crtc_id);
            if crtc_completed {
                if target.pending_token.is_some() || target.lifecycle.pending().is_some() {
                    return Err(KmsPresentationError::Frame(
                        KmsFrameError::UnexpectedSequence,
                    ));
                }
            } else if target.pending_token != Some(submission.token)
                || target.lifecycle.pending().map(|frame| frame.sequence())
                    != Some(submission.submission_sequence)
            {
                return Err(KmsPresentationError::Frame(
                    KmsFrameError::UnexpectedSequence,
                ));
            }
        }

        let drained = self
            .multi_crtc_tokens
            .cancel_all_after_event_stream_teardown();
        for submission in &drained {
            if let Some(target) = self.targets.get_mut(submission.presentation_target) {
                target.pending_token = None;
            }
        }
        self.refresh_event_stream_detached();
        Ok(drained.len())
    }

    /// Cancels single-CRTC token routes only after the event source has
    /// been quiesced and permanently detached. Lifecycle and output provenance
    /// are validated for the entire batch before either router or target state
    /// is mutated. Scanout disable and framebuffer retirement remain separate.
    pub fn cancel_single_crtc_routes_after_event_stream_teardown(
        &mut self,
    ) -> Result<usize, KmsPresentationError> {
        let submissions = self.tokens.pending_submissions();

        for submission in &submissions {
            let output = self.outputs.get(&submission.output_id).ok_or(
                KmsPresentationError::UnknownOutput {
                    output_id: submission.output_id,
                },
            )?;
            if output.generation != submission.output_generation
                || output.presentation_target != submission.presentation_target
                || output.presentation_target_generation
                    != submission.presentation_target_generation
                || output.crtc_id != submission.crtc_id
            {
                return Err(KmsPresentationError::Frame(
                    KmsFrameError::UnexpectedSequence,
                ));
            }
            let target = self
                .targets
                .get(submission.presentation_target)
                .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
            if target.pending_token != Some(submission.token)
                || target.lifecycle.pending().map(|frame| frame.sequence())
                    != Some(submission.submission_sequence)
            {
                return Err(KmsPresentationError::Frame(
                    KmsFrameError::UnexpectedSequence,
                ));
            }
        }

        let drained = self.tokens.cancel_all_after_event_stream_teardown();
        for submission in &drained {
            if let Some(target) = self.targets.get_mut(submission.presentation_target) {
                target.pending_token = None;
            }
        }
        self.refresh_event_stream_detached();
        Ok(drained.len())
    }

    fn refresh_event_stream_detached(&mut self) {
        self.event_stream_detached =
            self.tokens.pending_count() == 0 && self.multi_crtc_tokens.pending_crtc_count() == 0;
    }

    pub fn validate_scanout_disable(
        &self,
        output_id: u128,
        output_generation: u64,
    ) -> Result<(), KmsPresentationError> {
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
        if self.outputs.iter().any(|(id, entry)| {
            *id != output_id && entry.presentation_target == output.presentation_target
        }) || self.multi_crtc_tokens.is_crtc_pending(output.crtc_id)
        {
            return Err(KmsPresentationError::Frame(
                KmsFrameError::FrameAlreadyPending,
            ));
        }
        let target = self
            .targets
            .get(output.presentation_target)
            .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
        if target.pending_token.is_some() || target.lifecycle.is_disconnected() {
            return Err(KmsPresentationError::Frame(
                KmsFrameError::FrameAlreadyPending,
            ));
        }
        if target.lifecycle.pending().is_some() && !self.event_stream_detached {
            return Err(KmsPresentationError::EventStreamNotDetached);
        }
        Ok(())
    }

    pub fn disconnect_after_scanout_disabled(
        &mut self,
        output_id: u128,
        output_generation: u64,
        completion: KmsScanoutDisableCompletion,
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
        let active_device_generation =
            generations
                .active_device_generation()
                .ok_or(KmsPresentationError::Generation(
                    KmsGenerationError::DeviceNotActive,
                ))?;
        if completion.device_generation() != active_device_generation {
            return Err(KmsPresentationError::Generation(
                KmsGenerationError::DeviceGenerationMismatch {
                    expected: active_device_generation,
                    actual: completion.device_generation(),
                },
            ));
        }
        if completion.crtc_id() != output.crtc_id {
            return Err(KmsPresentationError::CrtcMismatch {
                expected: output.crtc_id,
                actual: completion.crtc_id(),
            });
        }
        self.validate_scanout_disable(output_id, output_generation)?;
        let target_id = output.presentation_target;
        self.outputs
            .remove(&output_id)
            .ok_or(KmsPresentationError::UnknownOutput { output_id })?;
        let mut target = self
            .targets
            .remove(target_id)
            .ok_or(KmsPresentationError::Frame(KmsFrameError::NoFramePending))?;
        Ok(target.lifecycle.disconnect_after_scanout_disabled())
    }

    pub fn pending_count(&self) -> usize {
        self.tokens.pending_count() + self.multi_crtc_tokens.pending_crtc_count()
    }

    pub fn registered_output_count(&self) -> usize {
        self.outputs.len()
    }
}
