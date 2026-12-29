// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Active DRM device and logical-output generation authority.

use std::collections::{HashMap, HashSet};

use crate::{
    KmsActivePresentationTargetGeneration, KmsPendingSubmission, KmsPresentationTargetId,
    KmsPresentationTargetRegistry,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsActiveOutputGeneration {
    pub output_id: u128,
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
    PresentationTargetAlreadyActive {
        target_id: u128,
    },
    DuplicatePresentationTargetInBatch {
        target_id: u128,
    },
    PresentationTargetCrtcAlreadyOwned {
        crtc_id: u32,
    },
    PresentationTargetNotActive {
        target_id: u128,
    },
    PresentationTargetGenerationExhausted {
        target_id: u128,
    },
    PresentationTargetGenerationMismatch {
        target_id: u128,
        expected: u64,
        actual: u64,
    },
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
    presentation_targets: KmsPresentationTargetRegistry,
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
        if self.presentation_targets.active_count() != 0 {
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
        self.presentation_targets.active(target_id)
    }

    pub fn active_presentation_target_count(&self) -> usize {
        self.presentation_targets.active_count()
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
    /// Device lifecycle admission remains here; target identity, generation
    /// history and exclusive CRTC ownership belong to the target registry.
    pub fn register_presentation_targets_batch(
        &mut self,
        targets: &[(KmsPresentationTargetId, u32)],
    ) -> Result<Vec<KmsActivePresentationTargetGeneration>, KmsGenerationError> {
        if self.active_device_generation.is_none() {
            return Err(KmsGenerationError::DeviceNotActive);
        }
        self.presentation_targets.register_batch(targets)
    }

    /// Preflights all target generations before a coordinated retirement.
    pub fn validate_retire_presentation_targets_batch(
        &self,
        targets: &[(KmsPresentationTargetId, u64)],
    ) -> Result<(), KmsGenerationError> {
        self.active_device_generation
            .ok_or(KmsGenerationError::DeviceNotActive)?;
        self.presentation_targets.validate_retire_batch(targets)
    }

    /// Retires presentation targets as one owner-thread state transition.
    pub fn retire_presentation_targets_batch(
        &mut self,
        targets: &[(KmsPresentationTargetId, u64)],
    ) -> Result<Vec<KmsActivePresentationTargetGeneration>, KmsGenerationError> {
        self.active_device_generation
            .ok_or(KmsGenerationError::DeviceNotActive)?;
        self.presentation_targets.retire_batch(targets)
    }

    pub fn retire_presentation_target(
        &mut self,
        target_id: KmsPresentationTargetId,
        generation: u64,
    ) -> Result<KmsActivePresentationTargetGeneration, KmsGenerationError> {
        self.presentation_targets.retire(target_id, generation)
    }

    /// Validates a complete logical-output retirement set without mutation.
    pub fn validate_retire_outputs_batch(
        &self,
        outputs: &[(u128, u64, u32)],
    ) -> Result<(), KmsGenerationError> {
        self.active_device_generation
            .ok_or(KmsGenerationError::DeviceNotActive)?;
        let mut seen = HashSet::with_capacity(outputs.len());
        for (output_id, generation, crtc_id) in outputs.iter().copied() {
            if !seen.insert(output_id) {
                return Err(KmsGenerationError::DuplicateOutputInBatch { output_id });
            }
            let active = self.active_outputs.get(&output_id).ok_or(
                KmsGenerationError::OutputNotActive { output_id },
            )?;
            if active.generation != generation {
                return Err(KmsGenerationError::OutputGenerationMismatch {
                    output_id,
                    expected: active.generation,
                    actual: generation,
                });
            }
            if active.crtc_id != crtc_id {
                return Err(KmsGenerationError::CrtcMismatch {
                    expected: active.crtc_id,
                    actual: crtc_id,
                });
            }
        }
        Ok(())
    }

    /// Retires all supplied logical outputs after a successful batch preflight.
    pub fn retire_outputs_batch(
        &mut self,
        outputs: &[(u128, u64, u32)],
    ) -> Result<Vec<KmsActiveOutputGeneration>, KmsGenerationError> {
        self.validate_retire_outputs_batch(outputs)?;
        let mut retired = Vec::with_capacity(outputs.len());
        for (output_id, _, _) in outputs.iter().copied() {
            if let Some(active) = self.active_outputs.remove(&output_id) {
                retired.push(active);
            }
        }
        Ok(retired)
    }

    /// Retires logical outputs and their physical targets as one authority
    /// transition. Both registries are fully preflighted before either changes.
    pub fn retire_outputs_and_targets_batch(
        &mut self,
        outputs: &[(u128, u64, u32)],
        targets: &[(KmsPresentationTargetId, u64)],
    ) -> Result<
        (Vec<KmsActiveOutputGeneration>, Vec<KmsActivePresentationTargetGeneration>),
        KmsGenerationError,
    > {
        self.validate_retire_outputs_batch(outputs)?;
        self.validate_retire_presentation_targets_batch(targets)?;

        let mut retired_outputs = Vec::with_capacity(outputs.len());
        for (output_id, _, _) in outputs.iter().copied() {
            if let Some(active) = self.active_outputs.remove(&output_id) {
                retired_outputs.push(active);
            }
        }

        // Target validation was completed before output mutation. The target
        // registry is private and cannot change between these owner-thread steps.
        let retired_targets = self
            .presentation_targets
            .retire_batch(targets)
            .expect("prevalidated presentation-target batch must remain valid");
        Ok((retired_outputs, retired_targets))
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
        let active_target = self
            .presentation_targets
            .active(submission.presentation_target)
            .ok_or(KmsGenerationError::PresentationTargetNotActive {
                target_id: submission.presentation_target.raw(),
            })?;
        if active_target.generation != submission.presentation_target_generation {
            return Err(KmsGenerationError::PresentationTargetGenerationMismatch {
                target_id: submission.presentation_target.raw(),
                expected: active_target.generation,
                actual: submission.presentation_target_generation,
            });
        }
        if active_target.crtc_id != submission.crtc_id {
            return Err(KmsGenerationError::CrtcMismatch {
                expected: active_target.crtc_id,
                actual: submission.crtc_id,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/generation_authority_tests.rs"]
mod tests;
