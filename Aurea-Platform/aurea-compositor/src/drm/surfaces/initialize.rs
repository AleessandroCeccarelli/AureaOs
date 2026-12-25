// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates native output topology discovery and transitional surface setup.

use crate::drm::{
    device::DrmDevice,
    discovery::discover_connected_outputs,
    output::DrmOutputDescriptor,
    surfaces::{
        topology::select_output_crtcs, DrmSurfaceInitFailure, DrmSurfaceManager,
        DrmSurfaceManagerError, ManagedDrmSurface,
    },
};

impl DrmSurfaceManager {
    /// Discovers outputs and creates transitional surfaces for usable connectors.
    pub fn initialize(device: &mut DrmDevice) -> Result<Self, DrmSurfaceInitFailure> {
        let descriptors = match discover_connected_outputs(device) {
            Ok(descriptors) => descriptors,
            Err(error) => {
                return Err(DrmSurfaceInitFailure {
                    partial_manager: Box::new(Self::new()),
                    cause: DrmSurfaceManagerError::Discovery(error.to_string()),
                });
            }
        };
        Self::from_descriptors(device, &descriptors)
    }

    pub fn from_descriptors(
        device: &mut DrmDevice,
        descriptors: &[DrmOutputDescriptor],
    ) -> Result<Self, DrmSurfaceInitFailure> {
        let mut manager = Self::new();
        let assignments = match select_output_crtcs(device, descriptors) {
            Ok(assignments) => assignments,
            Err(cause) => {
                return Err(DrmSurfaceInitFailure {
                    partial_manager: Box::new(manager),
                    cause,
                });
            }
        };

        // This is the remaining legacy boundary: topology selection above is
        // now independent, while surface allocation is still Smithay-backed.
        for assignment in assignments {
            if assignment.atomic_properties.is_none() {
                tracing::debug!(
                    output_id = %assignment.output_id,
                    "AureaOS: connector/CRTC atomic property set is incomplete; retaining legacy surface path"
                );
            }
            let surface = match device.create_kms_surface(
                assignment.crtc,
                assignment.mode,
                &[assignment.connector],
            ) {
                Ok(surface) => surface,
                Err(error) => {
                    return Err(DrmSurfaceInitFailure {
                        partial_manager: Box::new(manager),
                        cause: DrmSurfaceManagerError::SurfaceCreation {
                            output_id: assignment.output_id,
                            message: error.to_string(),
                        },
                    });
                }
            };

            manager.crtc_owners.insert(assignment.crtc, assignment.output_id);
            manager.surfaces.insert(
                assignment.output_id,
                ManagedDrmSurface {
                    output_id: assignment.output_id,
                    connector: assignment.connector,
                    native_modes: assignment.native_modes,
                    surface,
                },
            );
        }

        Ok(manager)
    }
}
