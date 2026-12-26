// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Strong ownership mapping from DRM framebuffer identity to concrete guards.

use std::collections::{HashMap, HashSet};

use aurea_drm::{DrmDeviceIdentity, DrmFramebufferId};

use crate::{DisplayOutputId, DisplayOutputRegistry};

use super::{DisplayFramebufferRecord, DisplayFramebufferRegistryError, DisplayFramebufferRetirementError};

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
    fn default() -> Self { Self { records: HashMap::new() } }
}

impl<G> DisplayFramebufferRegistry<G> {
    pub fn new() -> Self { Self::default() }

    /// Retains a guard only for a currently active output generation.
    pub fn insert(
        &mut self,
        expected_device: DrmDeviceIdentity,
        outputs: &DisplayOutputRegistry,
        output: DisplayOutputId,
        generation: u64,
        framebuffer: DrmFramebufferId,
        guard: G,
    ) -> Result<(), (DisplayFramebufferRegistryError, G)> {
        let Some(active) = outputs.get(output) else {
            return Err((DisplayFramebufferRegistryError::UnknownOutput(output), guard));
        };
        if active.generation() != generation {
            return Err((DisplayFramebufferRegistryError::OutputGenerationMismatch {
                expected: active.generation(),
                actual: generation,
            }, guard));
        }
        let device = active.device();
        if device != expected_device {
            return Err((DisplayFramebufferRegistryError::OutputDeviceMismatch {
                expected: expected_device,
                actual: device,
            }, guard));
        }
        let key = DisplayFramebufferKey { device, framebuffer };
        if self.records.contains_key(&key) {
            return Err((DisplayFramebufferRegistryError::DuplicateFramebuffer {
                device,
                framebuffer,
            }, guard));
        }
        self.records.insert(key, DisplayFramebufferRecord::new(
            device, framebuffer, output, generation, guard,
        ));
        Ok(())
    }

    /// Restores a record whose explicit framebuffer destruction failed.
    /// The original guard is returned unchanged if the key is already owned.
    pub fn restore(
        &mut self,
        record: DisplayFramebufferRecord<G>,
    ) -> Result<(), (DisplayFramebufferRegistryError, DisplayFramebufferRecord<G>)> {
        let key = DisplayFramebufferKey {
            device: record.device(),
            framebuffer: record.framebuffer(),
        };
        if self.records.contains_key(&key) {
            return Err((DisplayFramebufferRegistryError::DuplicateFramebuffer {
                device: key.device,
                framebuffer: key.framebuffer,
            }, record));
        }
        self.records.insert(key, record);
        Ok(())
    }

    /// Takes all and only the guards named by a KMS retirement result.
    ///
    /// The entire list is validated before any record is removed. A missing,
    /// duplicate or wrong-generation identity leaves the registry unchanged.
    /// The caller must explicitly destroy each returned guard; on failure it
    /// must restore the retained guard with restore.
    pub fn take_after_scanout_detached(
        &mut self,
        device: DrmDeviceIdentity,
        output: DisplayOutputId,
        generation: u64,
        framebuffers: &[DrmFramebufferId],
    ) -> Result<Vec<DisplayFramebufferRecord<G>>, DisplayFramebufferRegistryError> {
        let mut unique = HashSet::with_capacity(framebuffers.len());
        for framebuffer in framebuffers {
            if !unique.insert(*framebuffer) {
                return Err(DisplayFramebufferRegistryError::DuplicateRetirementId {
                    device,
                    framebuffer: *framebuffer,
                });
            }
            let key = DisplayFramebufferKey { device, framebuffer: *framebuffer };
            let Some(record) = self.records.get(&key) else {
                return Err(DisplayFramebufferRegistryError::MissingFramebuffer {
                    device,
                    framebuffer: *framebuffer,
                });
            };
            if record.output() != output || record.output_generation() != generation {
                return Err(DisplayFramebufferRegistryError::FramebufferOwnerMismatch {
                    framebuffer: *framebuffer,
                    output,
                    generation,
                });
            }
        }

        Ok(framebuffers.iter().filter_map(|framebuffer| {
            self.records.remove(&DisplayFramebufferKey {
                device,
                framebuffer: *framebuffer,
            })
        }).collect())
    }

    /// Destroys guards only after KMS has reported their scanout detachment.
    ///
    /// All IDs are validated before the first guard is removed. If destruction
    /// fails, the callback must return the original guard; it is restored under
    /// the same device/framebuffer/output-generation key before this method
    /// returns. Unprocessed guards remain registered.
    pub fn retire_after_scanout_detached<E>(
        &mut self,
        device: DrmDeviceIdentity,
        output: DisplayOutputId,
        generation: u64,
        framebuffers: &[DrmFramebufferId],
        mut destroy: impl FnMut(G) -> Result<(), (G, E)>,
    ) -> Result<(), DisplayFramebufferRetirementError<E>> {
        let mut unique = HashSet::with_capacity(framebuffers.len());
        for framebuffer in framebuffers {
            if !unique.insert(*framebuffer) {
                return Err(DisplayFramebufferRetirementError::Validation(
                    DisplayFramebufferRegistryError::DuplicateRetirementId {
                        device,
                        framebuffer: *framebuffer,
                    },
                ));
            }
            let key = DisplayFramebufferKey { device, framebuffer: *framebuffer };
            let Some(record) = self.records.get(&key) else {
                return Err(DisplayFramebufferRetirementError::Validation(
                    DisplayFramebufferRegistryError::MissingFramebuffer {
                        device,
                        framebuffer: *framebuffer,
                    },
                ));
            };
            if record.output() != output || record.output_generation() != generation {
                return Err(DisplayFramebufferRetirementError::Validation(
                    DisplayFramebufferRegistryError::FramebufferOwnerMismatch {
                        framebuffer: *framebuffer,
                        output,
                        generation,
                    },
                ));
            }
        }

        for framebuffer in framebuffers {
            let key = DisplayFramebufferKey { device, framebuffer: *framebuffer };
            let record = self.records.remove(&key).expect("validated framebuffer guard must remain registered");
            let (record_device, record_framebuffer, record_output, record_generation, guard) =
                record.into_parts();
            match destroy(guard) {
                Ok(()) => {}
                Err((guard, error)) => {
                    self.records.insert(key, DisplayFramebufferRecord::new(
                        record_device,
                        record_framebuffer,
                        record_output,
                        record_generation,
                        guard,
                    ));
                    return Err(DisplayFramebufferRetirementError::Destruction {
                        framebuffer: *framebuffer,
                        error,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn get(
        &self,
        device: DrmDeviceIdentity,
        framebuffer: DrmFramebufferId,
    ) -> Option<&DisplayFramebufferRecord<G>> {
        self.records.get(&DisplayFramebufferKey { device, framebuffer })
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}
