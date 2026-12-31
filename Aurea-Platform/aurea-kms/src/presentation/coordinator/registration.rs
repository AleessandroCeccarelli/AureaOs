// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Token- and generation-correlated KMS presentation coordination.

//! registration operations for the KMS presentation coordinator.

use super::*;

impl KmsPresentationCoordinator {
    pub fn new() -> Self {
        Self::default()
    }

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
        if self.event_stream_detached {
            return Err(KmsPresentationError::EventStreamAlreadyDetached);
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
        let active_target = generations
            .active_presentation_target(presentation_target)
            .ok_or(KmsPresentationError::Generation(
                KmsGenerationError::PresentationTargetNotActive {
                    target_id: presentation_target.raw(),
                },
            ))?;
        if active_target.generation != presentation_target_generation {
            return Err(KmsPresentationError::Generation(
                KmsGenerationError::PresentationTargetGenerationMismatch {
                    target_id: presentation_target.raw(),
                    expected: active_target.generation,
                    actual: presentation_target_generation,
                },
            ));
        }
        if active_target.crtc_id != crtc_id {
            return Err(KmsPresentationError::CrtcMismatch {
                expected: active_target.crtc_id,
                actual: crtc_id,
            });
        }
        self.targets
            .register(
                presentation_target,
                presentation_target_generation,
                crtc_id,
                initial_framebuffer,
            )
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

    pub fn validate_outputs_batch(
        &self,
        outputs: &[(u128, u64, KmsPresentationTargetId, u64, u32)],
        generations: &KmsGenerationAuthority,
    ) -> Result<(), KmsPresentationError> {
        if self.event_stream_detached {
            return Err(KmsPresentationError::EventStreamAlreadyDetached);
        }
        let mut seen = HashSet::with_capacity(outputs.len());
        for (
            output_id,
            output_generation,
            presentation_target,
            presentation_target_generation,
            crtc_id,
        ) in outputs.iter().copied()
        {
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
            let active_target = generations
                .active_presentation_target(presentation_target)
                .ok_or(KmsPresentationError::Generation(
                    KmsGenerationError::PresentationTargetNotActive {
                        target_id: presentation_target.raw(),
                    },
                ))?;
            if active_target.generation != presentation_target_generation {
                return Err(KmsPresentationError::Generation(
                    KmsGenerationError::PresentationTargetGenerationMismatch {
                        target_id: presentation_target.raw(),
                        expected: active_target.generation,
                        actual: presentation_target_generation,
                    },
                ));
            }
            if active_target.crtc_id != crtc_id {
                return Err(KmsPresentationError::CrtcMismatch {
                    expected: active_target.crtc_id,
                    actual: crtc_id,
                });
            }
            self.targets
                .validate_registration(
                    presentation_target,
                    presentation_target_generation,
                    crtc_id,
                    None,
                )
                .map_err(KmsPresentationError::Frame)?;
        }
        Ok(())
    }

    pub fn register_outputs_batch(
        &mut self,
        outputs: &[(u128, u64, KmsPresentationTargetId, u64, u32)],
        generations: &KmsGenerationAuthority,
    ) -> Result<(), KmsPresentationError> {
        self.validate_outputs_batch(outputs, generations)?;

        // One physical CRTC has one presentation lifecycle even when
        // multiple logical connectors consume it as a clone group. Register
        // each target exactly once, then bind every output to that shared
        // target. The complete batch was validated above, including the
        // target generation and CRTC for every binding.
        let mut registered_targets = HashSet::with_capacity(outputs.len());
        for (
            output_id,
            output_generation,
            presentation_target,
            presentation_target_generation,
            crtc_id,
        ) in outputs.iter().copied()
        {
            if registered_targets.insert(presentation_target) {
                self.targets
                    .register(
                        presentation_target,
                        presentation_target_generation,
                        crtc_id,
                        None,
                    )
                    .map_err(KmsPresentationError::Frame)?;
            }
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
            let target = self
                .targets
                .get(output.presentation_target)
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
                let target_still_bound = self
                    .outputs
                    .values()
                    .any(|entry| entry.presentation_target == output.presentation_target);
                if !target_still_bound {
                    self.targets.remove(output.presentation_target);
                }
            }
        }
        Ok(())
    }
}
