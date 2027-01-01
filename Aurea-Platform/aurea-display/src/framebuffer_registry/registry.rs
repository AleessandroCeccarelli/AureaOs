// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Strong ownership mapping from DRM framebuffer identity to concrete guards.

use std::collections::{HashMap, HashSet};

use aurea_drm::{DrmDeviceIdentity, DrmFramebufferId};
use aurea_kms::KmsPresentationTargetId;

use crate::{DisplayOutputId, DisplayOutputRegistry};

use super::{
    DisplayFramebufferRecord, DisplayFramebufferRegistryError, DisplayFramebufferRetirementError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct DisplayFramebufferKey {
    device: DrmDeviceIdentity,
    framebuffer: DrmFramebufferId,
}

/// Owns concrete framebuffer guards until KMS confirms that their scanout
/// reference has ended. The registry does not destroy guards implicitly.
#[derive(Debug)]
pub struct DisplayFramebufferRegistry<G> {
    records: HashMap<DisplayFramebufferKey, DisplayFramebufferRecord<G>>,
}

impl<G> Default for DisplayFramebufferRegistry<G> {
    fn default() -> Self {
        Self {
            records: HashMap::new(),
        }
    }
}

impl<G> DisplayFramebufferRegistry<G> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reserves map capacity before a coordinated multi-owner commit.
    /// A successful reservation makes subsequent insertion allocation-free
    /// for at least `additional` new framebuffer records.
    pub(crate) fn reserve_batch_capacity(
        &mut self,
        additional: usize,
    ) -> Result<(), DisplayFramebufferRegistryError> {
        self.records
            .try_reserve(additional)
            .map_err(|_| DisplayFramebufferRegistryError::CapacityReservationFailed)
    }

    /// Inserts entries whose output ownership and uniqueness were already
    /// validated by the published-resource coordinator. Capacity must have
    /// been reserved before this method is called.
    pub(crate) fn insert_prevalidated_batch(
        &mut self,
        entries: Vec<(
            DrmDeviceIdentity,
            DrmFramebufferId,
            u64,
            KmsPresentationTargetId,
            u64,
            DisplayOutputId,
            u64,
            G,
        )>,
    ) {
        for (
            device,
            framebuffer,
            device_generation,
            target,
            target_generation,
            output,
            generation,
            guard,
        ) in entries
        {
            let key = DisplayFramebufferKey {
                device,
                framebuffer,
            };
            let previous = self.records.insert(
                key,
                DisplayFramebufferRecord::new(
                    device,
                    framebuffer,
                    device_generation,
                    target,
                    target_generation,
                    output,
                    generation,
                    guard,
                ),
            );
            debug_assert!(
                previous.is_none(),
                "prevalidated framebuffer key became occupied"
            );
        }
    }

    /// Retains a guard only for a currently active output generation.
    pub fn insert(
        &mut self,
        expected_device: DrmDeviceIdentity,
        device_generation: u64,
        outputs: &DisplayOutputRegistry,
        output: DisplayOutputId,
        generation: u64,
        framebuffer: DrmFramebufferId,
        guard: G,
    ) -> Result<(), (DisplayFramebufferRegistryError, G)> {
        if device_generation == 0 {
            return Err((
                DisplayFramebufferRegistryError::InvalidDeviceGeneration,
                guard,
            ));
        }
        let Some(active) = outputs.get(output) else {
            return Err((
                DisplayFramebufferRegistryError::UnknownOutput(output),
                guard,
            ));
        };
        if active.generation() != generation {
            return Err((
                DisplayFramebufferRegistryError::OutputGenerationMismatch {
                    expected: active.generation(),
                    actual: generation,
                },
                guard,
            ));
        }
        let device = active.device();
        if device != expected_device {
            return Err((
                DisplayFramebufferRegistryError::OutputDeviceMismatch {
                    expected: expected_device,
                    actual: device,
                },
                guard,
            ));
        }
        let key = DisplayFramebufferKey {
            device,
            framebuffer,
        };
        if self.records.contains_key(&key) {
            return Err((
                DisplayFramebufferRegistryError::DuplicateFramebuffer {
                    device,
                    framebuffer,
                },
                guard,
            ));
        }
        self.records.insert(
            key,
            DisplayFramebufferRecord::new(
                device,
                framebuffer,
                device_generation,
                active.presentation_target(),
                active.presentation_target_generation(),
                output,
                generation,
                guard,
            ),
        );
        Ok(())
    }

    /// Atomically retains a complete batch of guards for active output
    /// generations. Every output and framebuffer key is validated before the
    /// registry is mutated. On rejection, every original guard is returned.
    pub fn insert_batch(
        &mut self,
        expected_device: DrmDeviceIdentity,
        device_generation: u64,
        outputs: &DisplayOutputRegistry,
        entries: Vec<(DisplayOutputId, u64, DrmFramebufferId, G)>,
    ) -> Result<(), (DisplayFramebufferRegistryError, Vec<G>)> {
        if device_generation == 0 {
            return Err((
                DisplayFramebufferRegistryError::InvalidDeviceGeneration,
                entries.into_iter().map(|(_, _, _, guard)| guard).collect(),
            ));
        }
        let mut keys = HashSet::with_capacity(entries.len());
        let mut owners = Vec::with_capacity(entries.len());
        let mut validation_error = None;

        for (output, generation, framebuffer, _) in &entries {
            let Some(active) = outputs.get(*output) else {
                validation_error = Some(DisplayFramebufferRegistryError::UnknownOutput(*output));
                break;
            };
            if active.generation() != *generation {
                validation_error =
                    Some(DisplayFramebufferRegistryError::OutputGenerationMismatch {
                        expected: active.generation(),
                        actual: *generation,
                    });
                break;
            }
            if active.device() != expected_device {
                validation_error = Some(DisplayFramebufferRegistryError::OutputDeviceMismatch {
                    expected: expected_device,
                    actual: active.device(),
                });
                break;
            }
            let key = DisplayFramebufferKey {
                device: expected_device,
                framebuffer: *framebuffer,
            };
            if self.records.contains_key(&key) || !keys.insert(key) {
                validation_error = Some(DisplayFramebufferRegistryError::DuplicateFramebuffer {
                    device: expected_device,
                    framebuffer: *framebuffer,
                });
                break;
            }
            owners.push((
                active.presentation_target(),
                active.presentation_target_generation(),
            ));
        }

        if let Some(error) = validation_error {
            let guards = entries.into_iter().map(|(_, _, _, guard)| guard).collect();
            return Err((error, guards));
        }

        for ((output, generation, framebuffer, guard), (target, target_generation)) in
            entries.into_iter().zip(owners)
        {
            let key = DisplayFramebufferKey {
                device: expected_device,
                framebuffer,
            };
            self.records.insert(
                key,
                DisplayFramebufferRecord::new(
                    expected_device,
                    framebuffer,
                    device_generation,
                    target,
                    target_generation,
                    output,
                    generation,
                    guard,
                ),
            );
        }
        Ok(())
    }

    /// Destroys guards only after KMS has reported their scanout detachment.
    ///
    /// All IDs are validated before the first guard is removed. If destruction
    /// fails, the callback must return the original guard; it is restored under
    /// the same device/framebuffer/presentation-target key before this method
    /// returns. Unprocessed guards remain registered.
    pub fn retire_after_scanout_detached<E>(
        &mut self,
        device: DrmDeviceIdentity,
        target: KmsPresentationTargetId,
        target_generation: u64,
        framebuffers: &[DrmFramebufferId],
        mut destroy: impl FnMut(G) -> Result<(), (G, E)>,
    ) -> Result<(), DisplayFramebufferRetirementError<E>> {
        for (index, framebuffer) in framebuffers.iter().enumerate() {
            if framebuffers[..index].contains(framebuffer) {
                return Err(DisplayFramebufferRetirementError::Validation(
                    DisplayFramebufferRegistryError::DuplicateRetirementId {
                        device,
                        framebuffer: *framebuffer,
                    },
                ));
            }
            let key = DisplayFramebufferKey {
                device,
                framebuffer: *framebuffer,
            };
            let Some(record) = self.records.get(&key) else {
                return Err(DisplayFramebufferRetirementError::Validation(
                    DisplayFramebufferRegistryError::MissingFramebuffer {
                        device,
                        framebuffer: *framebuffer,
                    },
                ));
            };
            if record.presentation_target() != target
                || record.presentation_target_generation() != target_generation
            {
                return Err(DisplayFramebufferRetirementError::Validation(
                    DisplayFramebufferRegistryError::FramebufferOwnerMismatch {
                        framebuffer: *framebuffer,
                        target,
                        generation: target_generation,
                    },
                ));
            }
        }

        for framebuffer in framebuffers {
            let key = DisplayFramebufferKey {
                device,
                framebuffer: *framebuffer,
            };
            let Some(record) = self.records.remove(&key) else {
                return Err(DisplayFramebufferRetirementError::Validation(
                    DisplayFramebufferRegistryError::MissingFramebuffer {
                        device,
                        framebuffer: *framebuffer,
                    },
                ));
            };
            let (
                record_device,
                record_framebuffer,
                record_device_generation,
                record_target,
                record_target_generation,
                record_output,
                record_generation,
                guard,
            ) = record.into_parts();
            match destroy(guard) {
                Ok(()) => {}
                Err((guard, error)) => {
                    self.records.insert(
                        key,
                        DisplayFramebufferRecord::new(
                            record_device,
                            record_framebuffer,
                            record_device_generation,
                            record_target,
                            record_target_generation,
                            record_output,
                            record_generation,
                            guard,
                        ),
                    );
                    return Err(DisplayFramebufferRetirementError::Destruction {
                        framebuffer: *framebuffer,
                        error,
                    });
                }
            }
        }
        Ok(())
    }

    /// Destroys one or more framebuffer guards after an exact matching
    /// presentation completion proved that their prior scanout ended.
    ///
    /// Unlike output-detach retirement, this operation does not mutate output
    /// membership or mode ownership. The caller must validate the completion's
    /// device/output/target generations and source-output provenance first.
    pub fn retire_after_scanout_completed<E>(
        &mut self,
        device: DrmDeviceIdentity,
        target: KmsPresentationTargetId,
        target_generation: u64,
        framebuffers: &[DrmFramebufferId],
        destroy: impl FnMut(G) -> Result<(), (G, E)>,
    ) -> Result<(), DisplayFramebufferRetirementError<E>> {
        self.retire_after_scanout_detached(device, target, target_generation, framebuffers, destroy)
    }

    pub fn get(
        &self,
        device: DrmDeviceIdentity,
        framebuffer: DrmFramebufferId,
    ) -> Option<&DisplayFramebufferRecord<G>> {
        self.records.get(&DisplayFramebufferKey {
            device,
            framebuffer,
        })
    }

    /// Looks up an observed framebuffer only when its retained owner record
    /// belongs to the exact active device generation supplied by the caller.
    /// A missing record remains unknown; no metadata is inferred from FB_ID.
    pub fn get_for_generation(
        &self,
        device: DrmDeviceIdentity,
        device_generation: u64,
        framebuffer: DrmFramebufferId,
    ) -> Result<Option<&DisplayFramebufferRecord<G>>, DisplayFramebufferRegistryError> {
        if device_generation == 0 {
            return Err(DisplayFramebufferRegistryError::InvalidDeviceGeneration);
        }
        let Some(record) = self.get(device, framebuffer) else {
            return Ok(None);
        };
        if record.device_generation() != device_generation {
            return Err(DisplayFramebufferRegistryError::DeviceGenerationMismatch {
                expected: device_generation,
                actual: record.device_generation(),
            });
        }
        Ok(Some(record))
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}
