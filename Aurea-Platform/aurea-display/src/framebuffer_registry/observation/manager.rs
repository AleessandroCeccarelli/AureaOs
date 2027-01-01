// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only join of physical DRM plane bindings with retained framebuffer guards.

use std::collections::HashSet;

use aurea_drm::{DrmCrtcId, DrmDeviceIdentity, DrmFramebufferId, DrmPlaneId};
use aurea_kms::KmsOwnedGbmScanoutFramebuffer;

use crate::{DisplayFramebufferRegistry, DisplayScanoutFramebufferObservationError};

use super::{
    DisplayOwnedScanoutFramebufferEvidence, DisplayScanoutFramebufferObservation,
    DisplayUnownedScanoutFramebufferObservation,
};

#[derive(Debug, Default, Clone, Copy)]
pub struct DisplayScanoutFramebufferObservationManager;

impl DisplayScanoutFramebufferObservationManager {
    /// Correlates active plane FB_ID/CRTC_ID pairs against exact-generation
    /// retained guards. Missing guards are explicitly unowned; stale-generation
    /// records and malformed bindings fail closed.
    pub fn resolve(
        &self,
        expected_device: DrmDeviceIdentity,
        expected_generation: u64,
        state: &aurea_kms::DrmScanoutStateSnapshot,
        registry: &DisplayFramebufferRegistry<KmsOwnedGbmScanoutFramebuffer>,
    ) -> Result<DisplayScanoutFramebufferObservation, DisplayScanoutFramebufferObservationError>
    {
        if state.device_identity() != expected_device {
            return Err(DisplayScanoutFramebufferObservationError::DeviceMismatch {
                expected: expected_device,
                actual: state.device_identity(),
            });
        }
        if expected_generation == 0 || state.device_generation() != expected_generation {
            return Err(
                DisplayScanoutFramebufferObservationError::GenerationMismatch {
                    expected: expected_generation,
                    actual: state.device_generation(),
                },
            );
        }

        let mut seen = HashSet::with_capacity(state.planes().len());
        let mut owned = Vec::new();
        let mut unowned = Vec::new();

        for item in state.planes() {
            let plane = DrmPlaneId::new(item.object_id);
            if !seen.insert(plane) {
                return Err(DisplayScanoutFramebufferObservationError::DuplicatePlane(
                    plane,
                ));
            }
            if item.framebuffer_id == 0 && item.crtc_id == 0 {
                continue;
            }
            if item.framebuffer_id == 0 || item.crtc_id == 0 {
                return Err(
                    DisplayScanoutFramebufferObservationError::PartialPlaneBinding {
                        plane,
                        framebuffer_id: item.framebuffer_id,
                        crtc_id: item.crtc_id,
                    },
                );
            }

            let raw_framebuffer = u32::try_from(item.framebuffer_id).map_err(|_| {
                DisplayScanoutFramebufferObservationError::InvalidFramebufferId {
                    plane,
                    value: item.framebuffer_id,
                }
            })?;
            let framebuffer = DrmFramebufferId::new(raw_framebuffer);
            let raw_crtc = u32::try_from(item.crtc_id).map_err(|_| {
                DisplayScanoutFramebufferObservationError::InvalidCrtcId {
                    plane,
                    value: item.crtc_id,
                }
            })?;
            let crtc = DrmCrtcId::new(raw_crtc);

            match registry
                .get_for_generation(expected_device, expected_generation, framebuffer)
                .map_err(DisplayScanoutFramebufferObservationError::Registry)?
            {
                Some(record) => owned.push(DisplayOwnedScanoutFramebufferEvidence {
                    plane,
                    crtc,
                    framebuffer,
                    presentation_target: record.presentation_target(),
                    presentation_target_generation: record.presentation_target_generation(),
                    allocation_output: record.allocation_output(),
                    allocation_output_generation: record.allocation_output_generation(),
                    allocation: record.guard().allocation(),
                }),
                None => unowned.push(DisplayUnownedScanoutFramebufferObservation {
                    plane,
                    crtc,
                    framebuffer,
                }),
            }
        }

        owned.sort_by_key(|item| item.plane);
        unowned.sort_by_key(|item| item.plane);
        Ok(DisplayScanoutFramebufferObservation::new(
            expected_generation,
            owned,
            unowned,
        ))
    }
}
