// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Generation and active-route registry for Display-issued presentation targets.

use std::collections::{HashMap, HashSet};

use crate::{KmsGenerationError, KmsPresentationTargetId};

use super::KmsActivePresentationTargetGeneration;

/// Owns target incarnations and exclusive physical-CRTC presentation leases.
///
/// Device activation is deliberately checked by the enclosing generation
/// authority. This registry owns only target identity, generation history and
/// the one-target-per-CRTC invariant.
#[derive(Debug, Default)]
pub(crate) struct KmsPresentationTargetRegistry {
    active: HashMap<KmsPresentationTargetId, KmsActivePresentationTargetGeneration>,
    last_generations: HashMap<KmsPresentationTargetId, u64>,
}

impl KmsPresentationTargetRegistry {
    pub(crate) fn active(
        &self,
        target_id: KmsPresentationTargetId,
    ) -> Option<KmsActivePresentationTargetGeneration> {
        self.active.get(&target_id).copied()
    }

    pub(crate) fn active_count(&self) -> usize {
        self.active.len()
    }

    pub(crate) fn register_batch(
        &mut self,
        targets: &[(KmsPresentationTargetId, u32)],
    ) -> Result<Vec<KmsActivePresentationTargetGeneration>, KmsGenerationError> {
        let mut seen_targets = HashSet::with_capacity(targets.len());
        let mut seen_crtcs = HashSet::with_capacity(targets.len());
        let mut prepared = Vec::with_capacity(targets.len());

        for (target_id, crtc_id) in targets.iter().copied() {
            let raw = target_id.raw();
            if !seen_targets.insert(target_id) {
                return Err(KmsGenerationError::DuplicatePresentationTargetInBatch {
                    target_id: raw,
                });
            }
            if self.active.contains_key(&target_id) {
                return Err(KmsGenerationError::PresentationTargetAlreadyActive { target_id: raw });
            }
            if !seen_crtcs.insert(crtc_id)
                || self.active.values().any(|active| active.crtc_id == crtc_id)
            {
                return Err(KmsGenerationError::PresentationTargetCrtcAlreadyOwned { crtc_id });
            }

            let previous = self.last_generations.get(&target_id).copied().unwrap_or(0);
            let generation = previous.checked_add(1).ok_or(
                KmsGenerationError::PresentationTargetGenerationExhausted { target_id: raw },
            )?;
            prepared.push(KmsActivePresentationTargetGeneration {
                target_id,
                generation,
                crtc_id,
            });
        }

        // All validation and checked arithmetic completed before publication.
        for active in &prepared {
            self.last_generations
                .insert(active.target_id, active.generation);
            self.active.insert(active.target_id, *active);
        }
        Ok(prepared)
    }

    /// Validates a complete target-retirement set without mutating ownership.
    pub(crate) fn validate_retire_batch(
        &self,
        targets: &[(KmsPresentationTargetId, u64)],
    ) -> Result<(), KmsGenerationError> {
        let mut seen = HashSet::with_capacity(targets.len());
        for (target_id, generation) in targets.iter().copied() {
            if !seen.insert(target_id) {
                return Err(KmsGenerationError::DuplicatePresentationTargetInBatch {
                    target_id: target_id.raw(),
                });
            }
            let active = self.active.get(&target_id).ok_or(
                KmsGenerationError::PresentationTargetNotActive {
                    target_id: target_id.raw(),
                },
            )?;
            if active.generation != generation {
                return Err(KmsGenerationError::PresentationTargetGenerationMismatch {
                    target_id: target_id.raw(),
                    expected: active.generation,
                    actual: generation,
                });
            }
        }
        Ok(())
    }

    /// Retires a complete validated set; no fallible work follows preflight.
    pub(crate) fn retire_batch(
        &mut self,
        targets: &[(KmsPresentationTargetId, u64)],
    ) -> Result<Vec<KmsActivePresentationTargetGeneration>, KmsGenerationError> {
        self.validate_retire_batch(targets)?;
        Ok(self.retire_batch_prevalidated(targets))
    }

    /// Removes entries after the caller has validated the complete set while
    /// retaining exclusive mutable access to this registry.
    pub(crate) fn retire_batch_prevalidated(
        &mut self,
        targets: &[(KmsPresentationTargetId, u64)],
    ) -> Vec<KmsActivePresentationTargetGeneration> {
        let mut retired = Vec::with_capacity(targets.len());
        for (target_id, _) in targets.iter().copied() {
            if let Some(active) = self.active.remove(&target_id) {
                retired.push(active);
            }
        }
        retired
    }

    pub(crate) fn retire(
        &mut self,
        target_id: KmsPresentationTargetId,
        generation: u64,
    ) -> Result<KmsActivePresentationTargetGeneration, KmsGenerationError> {
        self.retire_batch(&[(target_id, generation)])
            .map(|mut retired| retired.remove(0))
    }
}
