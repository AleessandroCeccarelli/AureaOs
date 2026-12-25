// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native connector/encoder/CRTC topology discovery.
//!
//! This module selects physical output routes using AureaOS KMS policy. It
//! also observes atomic property availability, but creates no surface,
//! presenter, framebuffer or rendering resource.

mod properties;
use properties::{AtomicOutputProperties, discover_atomic_output_properties};

use std::collections::HashSet;

use aurea_drm::DrmCrtcId;
use aurea_kms::select_crtc;
use drm::control::{Device as DrmControlDevice, connector, crtc};

use crate::drm::{
    device::DrmDevice,
    output::DrmOutputDescriptor,
    surfaces::DrmSurfaceManagerError,
};

/// A validated physical output assignment, independent of presentation.
pub(super) struct OutputCrtcAssignment {
    pub(super) output_id: crate::output::OutputId,
    pub(super) connector: connector::Handle,
    pub(super) crtc: crtc::Handle,
    pub(super) mode: drm::control::Mode,
    pub(super) native_modes: Vec<(crate::drm::output::DrmModeInfo, drm::control::Mode)>,
    pub(super) atomic_properties: Option<AtomicOutputProperties>,
}

/// Discovers compatible CRTC assignments without creating KMS surfaces.
pub(super) fn select_output_crtcs(
    device: &DrmDevice,
    descriptors: &[DrmOutputDescriptor],
) -> Result<Vec<OutputCrtcAssignment>, DrmSurfaceManagerError> {
    let native_device = device.native_kms_device()
        .map_err(|error| DrmSurfaceManagerError::Discovery(error.to_string()))?;
    let resources = native_device.resource_handles()
        .map_err(|error| DrmSurfaceManagerError::Discovery(error.to_string()))?;
    let available_crtcs = resources.crtcs().to_vec();
    let mut reserved = HashSet::<DrmCrtcId>::new();
    let mut assignments = Vec::new();

    for descriptor in descriptors {
        let output_id = descriptor.id();
        let connector_handle = descriptor.connector_handle()
            .ok_or(DrmSurfaceManagerError::MissingNativeConfiguration(output_id))?;
        let mode = descriptor.native_mode()
            .ok_or(DrmSurfaceManagerError::MissingNativeConfiguration(output_id))?;
        let connector_info = native_device.get_connector(connector_handle, true)
            .map_err(|error| DrmSurfaceManagerError::ConnectorQuery {
                output_id, message: error.to_string(),
            })?;
        if connector_info.state() != connector::State::Connected {
            continue;
        }

        let mut compatible_crtcs = Vec::new();
        for encoder_handle in connector_info.encoders() {
            let encoder = native_device.get_encoder(*encoder_handle)
                .map_err(|error| DrmSurfaceManagerError::EncoderQuery {
                    output_id,
                    encoder_id: u32::from(*encoder_handle),
                    message: error.to_string(),
                })?;
            compatible_crtcs.extend(resources.filter_crtcs(encoder.possible_crtcs())
                .into_iter()
                .map(|handle| DrmCrtcId::new(u32::from(handle))));
        }
        compatible_crtcs.sort_unstable();
        compatible_crtcs.dedup();

        let current_crtc = connector_info.current_encoder()
            .and_then(|handle| native_device.get_encoder(handle).ok())
            .and_then(|encoder| encoder.crtc())
            .map(|handle| DrmCrtcId::new(u32::from(handle)));
        let available_ids = available_crtcs.iter()
            .map(|handle| DrmCrtcId::new(u32::from(*handle)))
            .collect::<Vec<_>>();
        let reserved_ids = reserved.iter().copied().collect::<Vec<_>>();
        let selected = select_crtc(
            &available_ids, &compatible_crtcs, current_crtc, &reserved_ids,
        ).ok_or(DrmSurfaceManagerError::NoCompatibleCrtc(output_id))?;
        let crtc = resources.crtcs().iter().copied()
            .find(|handle| u32::from(*handle) == selected.raw())
            .ok_or(DrmSurfaceManagerError::NoCompatibleCrtc(output_id))?;
        if !reserved.insert(selected) {
            return Err(DrmSurfaceManagerError::DuplicateCrtc(crtc));
        }

        let atomic_properties = discover_atomic_output_properties(
            &native_device, connector_handle, crtc,
        ).map_err(DrmSurfaceManagerError::Discovery)?;

        assignments.push(OutputCrtcAssignment {
            output_id,
            connector: connector_handle,
            crtc,
            mode,
            native_modes: descriptor.native_modes().to_vec(),
            atomic_properties,
        });
    }

    Ok(assignments)
}
