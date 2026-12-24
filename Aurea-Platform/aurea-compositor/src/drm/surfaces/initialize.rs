// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Discovers connected DRM outputs and initializes their native KMS surfaces.

use std::{collections::HashSet, os::fd::OwnedFd};

use aurea_drm::DrmCrtcId;
use aurea_kms::{select_crtc, LinuxDrmDevice};

use drm::control::{Device as DrmControlDevice, connector};

use crate::drm::{
    device::DrmDevice,
    discovery::discover_connected_outputs,
    output::DrmOutputDescriptor,
    surfaces::{
        DrmSurfaceInitFailure, DrmSurfaceManager, DrmSurfaceManagerError, ManagedDrmSurface,
    },
};

impl DrmSurfaceManager {
    /// Discovers outputs and creates one KMS surface for each usable connector.
    ///
    /// Each connector is checked against its encoder's possible CRTC mask.
    /// The selected CRTC is also checked against the manager's existing
    /// assignments before Smithay is asked to create the surface.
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

        macro_rules! fail {
            ($cause:expr) => {{
                return Err(DrmSurfaceInitFailure {
                    partial_manager: Box::new(manager),
                    cause: $cause,
                });
            }};
        }

        // Connector/encoder discovery uses Aurea KMS over a descriptor cloned
        // from Aurea Session. Smithay remains only at the legacy surface
        // constructor below.
        let native_descriptor = match device.try_clone_session_fd() {
            Ok(descriptor) => descriptor,
            Err(error) => fail!(DrmSurfaceManagerError::Discovery(error.to_string())),
        };
        let identity = match device.identity() {
            Ok(identity) => identity,
            Err(error) => fail!(DrmSurfaceManagerError::Discovery(error.to_string())),
        };
        let native_device = LinuxDrmDevice::<OwnedFd>::from_session_descriptor(native_descriptor, identity);

        let resources = match native_device.resource_handles() {
            Ok(resources) => resources,
            Err(error) => fail!(DrmSurfaceManagerError::Discovery(error.to_string())),
        };
        let available_crtcs = resources.crtcs().to_vec();
        let mut reserved = HashSet::<DrmCrtcId>::new();

        for descriptor in descriptors {
            let output_id = descriptor.id();
            let connector_handle = match descriptor.connector_handle() {
                Some(handle) => handle,
                None => fail!(DrmSurfaceManagerError::MissingNativeConfiguration(
                    output_id
                )),
            };
            let mode = match descriptor.native_mode() {
                Some(mode) => mode,
                None => fail!(DrmSurfaceManagerError::MissingNativeConfiguration(
                    output_id
                )),
            };

            let connector_info = match native_device.get_connector(connector_handle, true) {
                Ok(info) => info,
                Err(error) => fail!(DrmSurfaceManagerError::ConnectorQuery {
                    output_id,
                    message: error.to_string(),
                }),
            };

            if connector_info.state() != connector::State::Connected {
                continue;
            }

            // Build AureaOS-owned CRTC candidates from the kernel encoder masks.
            // Selection policy and DRM resource queries live in Aurea KMS.
            let mut compatible_crtcs = Vec::new();
            for encoder_handle in connector_info.encoders() {
                let encoder = match native_device.get_encoder(*encoder_handle) {
                    Ok(encoder) => encoder,
                    Err(error) => fail!(DrmSurfaceManagerError::EncoderQuery {
                        output_id,
                        encoder_id: u32::from(*encoder_handle),
                        message: error.to_string(),
                    }),
                };
                compatible_crtcs.extend(
                    resources
                        .filter_crtcs(encoder.possible_crtcs())
                        .into_iter()
                        .map(|handle| DrmCrtcId::new(u32::from(handle))),
                );
            }
            compatible_crtcs.sort_unstable();
            compatible_crtcs.dedup();

            let current_crtc = connector_info
                .current_encoder()
                .and_then(|encoder_handle| native_device.get_encoder(encoder_handle).ok())
                .and_then(|encoder| encoder.crtc())
                .map(|handle| DrmCrtcId::new(u32::from(handle)));

            let reserved_crtcs = reserved.iter().copied().collect::<Vec<_>>();
            let crtc_id = match select_crtc(
                &available_crtcs
                    .iter()
                    .map(|handle| DrmCrtcId::new(u32::from(*handle)))
                    .collect::<Vec<_>>(),
                &compatible_crtcs,
                current_crtc,
                &reserved_crtcs,
            ) {
                Some(crtc) => crtc,
                None => fail!(DrmSurfaceManagerError::NoCompatibleCrtc(output_id)),
            };
            let crtc = match resources
                .crtcs()
                .iter()
                .copied()
                .find(|handle| u32::from(*handle) == crtc_id.raw())
            {
                Some(handle) => handle,
                None => fail!(DrmSurfaceManagerError::NoCompatibleCrtc(output_id)),
            };
            if !reserved.insert(crtc_id) {
                fail!(DrmSurfaceManagerError::DuplicateCrtc(crtc));
            }

            let surface = match device
                .device_mut()
                .create_surface(crtc, mode, &[connector_handle])
            {
                Ok(surface) => surface,
                Err(error) => fail!(DrmSurfaceManagerError::SurfaceCreation {
                    output_id,
                    message: error.to_string(),
                }),
            };

            manager.crtc_owners.insert(crtc, output_id);
            manager.surfaces.insert(
                output_id,
                ManagedDrmSurface {
                    output_id,
                    connector: connector_handle,
                    native_modes: descriptor.native_modes().to_vec(),
                    surface,
                },
            );
        }

        Ok(manager)
    }
}
