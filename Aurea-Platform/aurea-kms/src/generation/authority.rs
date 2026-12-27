// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Active DRM device and logical-output generation authority.

use std::collections::{HashMap, HashSet};

use crate::{KmsPendingSubmission, KmsPresentationTargetId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsActiveOutputGeneration {
    pub output_id: u128,
    pub generation: u64,
    pub crtc_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsActivePresentationTargetGeneration {
    pub target_id: KmsPresentationTargetId,
    pub generation: u64,
    pub crtc_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsGenerationError {
    DeviceAlreadyActive,
    DeviceNotActive,
    DeviceGenerationNotMonotonic,
    OutputsStillActive,
    PresentationTargetsStillActive,
    OutputAlreadyActive {
        output_id: u128,
    },
    DuplicateOutputInBatch {
        output_id: u128,
    },
    OutputNotActive {
        output_id: u128,
    },
    OutputGenerationNotMonotonic {
        output_id: u128,
    },
    OutputGenerationExhausted {
        output_id: u128,
    },
    DeviceGenerationMismatch {
        expected: u64,
        actual: u64,
    },
    OutputGenerationMismatch {
        output_id: u128,
        expected: u64,
        actual: u64,
    },
    CrtcMismatch {
        expected: u32,
        actual: u32,
    },
    UnknownOutput {
        output_id: u128,
    },
    PresentationTargetAlreadyActive { target_id: u128 },
    DuplicatePresentationTargetInBatch { target_id: u128 },
    PresentationTargetCrtcAlreadyOwned { crtc_id: u32 },
    PresentationTargetNotActive { target_id: u128 },
    PresentationTargetGenerationExhausted { target_id: u128 },
    PresentationTargetGenerationMismatch { target_id: u128, expected: u64, actual: u64 },
}

/// Authoritative active-generation registry for one KMS device lifecycle.
///
/// The owner must call `activate_device` only after a successful device open,
/// and `deactivate_device` only after all device resources and the old event
/// stream have been torn down. Output generations are monotonically increased
/// per logical output identity and never reset across device reactivation.
#[derive(Debug, Default)]
pub struct KmsGenerationAuthority {
    active_device_generation: Option<u64>,
    last_device_generation: u64,
    active_outputs: HashMap<u128, KmsActiveOutputGeneration>,
    last_output_generations: HashMap<u128, u64>,
    active_presentation_targets: HashMap<KmsPresentationTargetId, KmsActivePresentationTargetGeneration>,
    last_presentation_target_generations: HashMap<KmsPresentationTargetId, u64>,
}

impl KmsGenerationAuthority {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn active_device_generation(&self) -> Option<u64> {
        self.active_device_generation
    }

    pub fn active_output(&self, output_id: u128) -> Option<KmsActiveOutputGeneration> {
        self.active_outputs.get(&output_id).copied()
    }

    pub fn active_output_count(&self) -> usize {
        self.active_outputs.len()
    }

    pub fn activate_device(&mut self, generation: u64) -> Result<(), KmsGenerationError> {
        if self.active_device_generation.is_some() {
            return Err(KmsGenerationError::DeviceAlreadyActive);
        }
        if !self.active_outputs.is_empty() {
            return Err(KmsGenerationError::OutputsStillActive);
        }
        if generation == 0 || generation <= self.last_device_generation {
            return Err(KmsGenerationError::DeviceGenerationNotMonotonic);
        }
        self.last_device_generation = generation;
        self.active_device_generation = Some(generation);
        Ok(())
    }

    pub fn deactivate_device(&mut self, generation: u64) -> Result<(), KmsGenerationError> {
        let active = self
            .active_device_generation
            .ok_or(KmsGenerationError::DeviceNotActive)?;
        if active != generation {
            return Err(KmsGenerationError::DeviceGenerationMismatch {
                expected: active,
                actual: generation,
            });
        }
        if !self.active_outputs.is_empty() {
            return Err(KmsGenerationError::OutputsStillActive);
        }
        if !self.active_presentation_targets.is_empty() {
            return Err(KmsGenerationError::PresentationTargetsStillActive);
        }
        self.active_device_generation = None;
        Ok(())
    }

    pub fn register_output(
        &mut self,
        output_id: u128,
        crtc_id: u32,
    ) -> Result<KmsActiveOutputGeneration, KmsGenerationError> {
        if self.active_device_generation.is_none() {
            return Err(KmsGenerationError::DeviceNotActive);
        }
        if self.active_outputs.contains_key(&output_id) {
            return Err(KmsGenerationError::OutputAlreadyActive { output_id });
        }
        let previous = self
            .last_output_generations
            .get(&output_id)
            .copied()
            .unwrap_or(0);
        let generation = previous
            .checked_add(1)
            .ok_or(KmsGenerationError::OutputGenerationExhausted { output_id })?;
        let active = KmsActiveOutputGeneration {
            output_id,
            generation,
            crtc_id,
        };
        self.last_output_generations.insert(output_id, generation);
        self.active_outputs.insert(output_id, active);
        Ok(active)
    }

    /// Registers a complete set of new logical outputs atomically.
    ///
    /// The entire input is validated before either generation history or the
    /// active-output map is mutated. This operation is intentionally limited
    /// to previously inactive logical IDs; replacing an active incarnation
    /// requires a separate transition protocol and cannot be expressed here.
    pub fn register_outputs_batch(
        &mut self,
        outputs: &[(u128, u32)],
    ) -> Result<Vec<KmsActiveOutputGeneration>, KmsGenerationError> {
        if self.active_device_generation.is_none() {
            return Err(KmsGenerationError::DeviceNotActive);
        }

        let mut seen = HashSet::with_capacity(outputs.len());
        let mut prepared = Vec::with_capacity(outputs.len());
        for (output_id, crtc_id) in outputs.iter().copied() {
            if !seen.insert(output_id) {
                return Err(KmsGenerationError::DuplicateOutputInBatch { output_id });
            }
            if self.active_outputs.contains_key(&output_id) {
                return Err(KmsGenerationError::OutputAlreadyActive { output_id });
            }
            let previous = self
                .last_output_generations
                .get(&output_id)
                .copied()
                .unwrap_or(0);
            let generation = previous
                .checked_add(1)
                .ok_or(KmsGenerationError::OutputGenerationExhausted { output_id })?;
            prepared.push(KmsActiveOutputGeneration {
                output_id,
                generation,
                crtc_id,
            });
        }

        // No fallible operation remains after this point: commit the validated
        // generations as one owner-thread mutation.
        for active in &prepared {
            self.last_output_generations
                .insert(active.output_id, active.generation);
            self.active_outputs.insert(active.output_id, *active);
        }
        Ok(prepared)
    }

    pub fn active_presentation_target(
        &self,
        target_id: KmsPresentationTargetId,
    ) -> Option<KmsActivePresentationTargetGeneration> {
        self.active_presentation_targets.get(&target_id).copied()
    }

    pub fn active_presentation_target_count(&self) -> usize {
        self.active_presentation_targets.len()
    }

    /// Registers one validated Display-issued presentation target.
    pub fn register_presentation_target(
        &mut self,
        target_id: KmsPresentationTargetId,
        crtc_id: u32,
    ) -> Result<KmsActivePresentationTargetGeneration, KmsGenerationError> {
        self.register_presentation_targets_batch(&[(target_id, crtc_id)])
            .map(|mut targets| targets.remove(0))
    }

    /// Atomically activates a complete set of presentation targets.
    ///
    /// IDs are supplied by Display after route validation. Generation history
    /// survives retirement and device reactivation; active targets prevent
    /// device deactivation until their scanout lifecycle has been retired.
    pub fn register_presentation_targets_batch(
        &mut self,
        targets: &[(KmsPresentationTargetId, u32)],
    ) -> Result<Vec<KmsActivePresentationTargetGeneration>, KmsGenerationError> {
        if self.active_device_generation.is_none() {
            return Err(KmsGenerationError::DeviceNotActive);
        }

        let mut seen = HashSet::with_capacity(targets.len());
        let mut seen_crtcs = HashSet::with_capacity(targets.len());
        let mut prepared = Vec::with_capacity(targets.len());
        for (target_id, crtc_id) in targets.iter().copied() {
            let raw = target_id.raw();
            if !seen.insert(target_id) {
                return Err(KmsGenerationError::DuplicatePresentationTargetInBatch {
                    target_id: raw,
                });
            }
            if self.active_presentation_targets.contains_key(&target_id) {
                return Err(KmsGenerationError::PresentationTargetAlreadyActive {
                    target_id: raw,
                });
            }
            if !seen_crtcs.insert(crtc_id)
                || self.active_presentation_targets.values().any(|active| active.crtc_id == crtc_id)
            {
                return Err(KmsGenerationError::PresentationTargetCrtcAlreadyOwned { crtc_id });
            }
            let previous = self
                .last_presentation_target_generations
                .get(&target_id)
                .copied()
                .unwrap_or(0);
            let generation = previous.checked_add(1).ok_or(
                KmsGenerationError::PresentationTargetGenerationExhausted { target_id: raw },
            )?;
            prepared.push(KmsActivePresentationTargetGeneration {
                target_id,
                generation,
                crtc_id,
            });
        }

        for active in &prepared {
            self.last_presentation_target_generations
                .insert(active.target_id, active.generation);
            self.active_presentation_targets
                .insert(active.target_id, *active);
        }
        Ok(prepared)
    }

    pub fn retire_presentation_target(
        &mut self,
        target_id: KmsPresentationTargetId,
        generation: u64,
    ) -> Result<KmsActivePresentationTargetGeneration, KmsGenerationError> {
        let active = self
            .active_presentation_targets
            .get(&target_id)
            .copied()
            .ok_or(KmsGenerationError::PresentationTargetNotActive {
                target_id: target_id.raw(),
            })?;
        if active.generation != generation {
            return Err(KmsGenerationError::PresentationTargetGenerationMismatch {
                target_id: target_id.raw(),
                expected: active.generation,
                actual: generation,
            });
        }
        self.active_presentation_targets.remove(&target_id);
        Ok(active)
    }

    pub fn retire_output(
        &mut self,
        output_id: u128,
        generation: u64,
    ) -> Result<KmsActiveOutputGeneration, KmsGenerationError> {
        let active = self
            .active_outputs
            .get(&output_id)
            .copied()
            .ok_or(KmsGenerationError::OutputNotActive { output_id })?;
        if active.generation != generation {
            return Err(KmsGenerationError::OutputGenerationMismatch {
                output_id,
                expected: active.generation,
                actual: generation,
            });
        }
        self.active_outputs.remove(&output_id);
        Ok(active)
    }

    /// Validates all generation and route identities before an event is
    /// allowed to mutate the pending-token table or output lifecycle.
    pub fn validate_submission(
        &self,
        submission: &KmsPendingSubmission,
    ) -> Result<(), KmsGenerationError> {
        let active_device = self
            .active_device_generation
            .ok_or(KmsGenerationError::DeviceNotActive)?;
        if submission.device_generation != active_device {
            return Err(KmsGenerationError::DeviceGenerationMismatch {
                expected: active_device,
                actual: submission.device_generation,
            });
        }
        let active_output = self.active_outputs.get(&submission.output_id).ok_or(
            KmsGenerationError::UnknownOutput {
                output_id: submission.output_id,
            },
        )?;
        if submission.output_generation != active_output.generation {
            return Err(KmsGenerationError::OutputGenerationMismatch {
                output_id: submission.output_id,
                expected: active_output.generation,
                actual: submission.output_generation,
            });
        }
        if submission.crtc_id != active_output.crtc_id {
            return Err(KmsGenerationError::CrtcMismatch {
                expected: active_output.crtc_id,
                actual: submission.crtc_id,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_generation_must_advance_after_deactivation() {
        let mut authority = KmsGenerationAuthority::new();
        authority.activate_device(1).unwrap();
        assert_eq!(
            authority.activate_device(2),
            Err(KmsGenerationError::DeviceAlreadyActive)
        );
        authority.deactivate_device(1).unwrap();
        assert_eq!(
            authority.activate_device(1),
            Err(KmsGenerationError::DeviceGenerationNotMonotonic)
        );
        authority.activate_device(2).unwrap();
    }

    #[test]
    fn device_cannot_deactivate_while_outputs_remain_active() {
        let mut authority = KmsGenerationAuthority::new();
        authority.activate_device(1).unwrap();
        authority.register_output(10, 20).unwrap();
        assert_eq!(
            authority.deactivate_device(1),
            Err(KmsGenerationError::OutputsStillActive)
        );
    }

    #[test]
    fn output_generation_advances_when_logical_output_is_recreated() {
        let mut authority = KmsGenerationAuthority::new();
        authority.activate_device(1).unwrap();
        let first = authority.register_output(10, 20).unwrap();
        authority.retire_output(10, first.generation).unwrap();
        let second = authority.register_output(10, 20).unwrap();
        assert_eq!(first.generation, 1);
        assert_eq!(second.generation, 2);
    }

    #[test]
    fn stale_output_retirement_cannot_remove_new_generation() {
        let mut authority = KmsGenerationAuthority::new();
        authority.activate_device(1).unwrap();
        let first = authority.register_output(10, 20).unwrap();
        assert_eq!(
            authority.retire_output(10, first.generation + 1),
            Err(KmsGenerationError::OutputGenerationMismatch {
                output_id: 10,
                expected: first.generation,
                actual: first.generation + 1,
            })
        );
        assert_eq!(authority.active_output(10), Some(first));
    }

    #[test]
    fn submission_validation_checks_device_output_and_crtc_generations() {
        let mut authority = KmsGenerationAuthority::new();
        authority.activate_device(4).unwrap();
        let output = authority.register_output(99, 12).unwrap();
        let valid = KmsPendingSubmission {
            token: crate::KmsSubmissionToken::from_kernel_user_data(7).unwrap(),
            device_generation: 4,
            output_id: output.output_id,
            output_generation: output.generation,
            crtc_id: output.crtc_id,
            submission_sequence: 1,
        };
        assert_eq!(authority.validate_submission(&valid), Ok(()));

        let mut stale = valid;
        stale.device_generation = 3;
        assert_eq!(
            authority.validate_submission(&stale),
            Err(KmsGenerationError::DeviceGenerationMismatch {
                expected: 4,
                actual: 3
            })
        );
        stale = valid;
        stale.output_generation += 1;
        assert!(matches!(
            authority.validate_submission(&stale),
            Err(KmsGenerationError::OutputGenerationMismatch { .. })
        ));
        stale = valid;
        stale.crtc_id = 13;
        assert_eq!(
            authority.validate_submission(&stale),
            Err(KmsGenerationError::CrtcMismatch {
                expected: 12,
                actual: 13
            })
        );
    }
}
