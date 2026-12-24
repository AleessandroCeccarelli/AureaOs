// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Discovers connected DRM connectors and converts them into output descriptors.

use std::{error::Error, fmt, os::fd::OwnedFd};

use aurea_kms::LinuxDrmDevice;
use drm::control::{Device as DrmControlDevice, Mode, ModeFlags, ModeTypeFlags, connector};

use super::{connector_identity::DrmConnectorIdentity, edid::EdidInfo};

use crate::drm::{
    device::DrmDevice,
    output::{DrmModeInfo, DrmOutputDescriptor},
};

use crate::output::OutputId;

/// Errors produced while discovering DRM outputs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrmDiscoveryError {
    /// The DRM device is currently inactive.
    DeviceInactive,

    /// The DRM device could not provide its resource handles.
    ResourceQueryFailed(String),

    /// The DRM device could not provide connector information.
    ConnectorQueryFailed { connector_id: u32, message: String },
}

impl fmt::Display for DrmDiscoveryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeviceInactive => {
                formatter.write_str("Cannot discover DRM outputs while the device is inactive")
            }
            Self::ResourceQueryFailed(message) => {
                write!(formatter, "Failed to query DRM resources: {message}")
            }
            Self::ConnectorQueryFailed {
                connector_id,
                message,
            } => {
                write!(
                    formatter,
                    "Failed to query DRM connector {connector_id}: {message}"
                )
            }
        }
    }
}

impl Error for DrmDiscoveryError {}

/// Derives a globally unique output ID from a DRM device and connector.
///
/// The upper 64 bits contain the DRM device identifier.
/// The lower 32 bits contain the connector identifier.
fn output_id_for_connector(device_id: u64, connector_id: u32) -> OutputId {
    (u128::from(device_id) << 32) | u128::from(connector_id)
}

/// Extracts the DRM device identifier from an output ID.
/// Reads and validates the connector's immutable EDID property.
///
/// Missing, malformed, or unreadable EDID is non-fatal: the output remains
/// usable, but must not receive an automatically inferred persistent identity.
fn read_connector_edid(
    device: &LinuxDrmDevice<OwnedFd>,
    connector: connector::Handle,
) -> Option<EdidInfo> {
    let properties = device.get_properties(connector).ok()?;

    properties.iter().find_map(|(handle, raw_value)| {
        let property = device.get_property(*handle).ok()?;
        if property.name().to_bytes() != b"EDID" {
            return None;
        }

        let blob_id = property.value_type().convert_value(*raw_value).as_blob()?;
        let bytes = device.get_property_blob(blob_id).ok()?;
        EdidInfo::parse(&bytes)
    })
}

/// Calculates the mode's real vertical refresh in millihertz from its
/// pixel clock and complete timing totals.
///
/// The convenience vrefresh accessor rounds to integer hertz, which collapses
/// distinct timings such as 59.94 Hz and 60.00 Hz. Keep the fractional rate
/// used by the kernel timing model, including interlace/doublescan/vscan.
fn mode_refresh_millihz(mode: Mode) -> u32 {
    let (_, _, htotal) = mode.hsync();
    let (_, _, vtotal) = mode.vsync();
    if htotal == 0 || vtotal == 0 {
        return 0;
    }

    let mut numerator = u64::from(mode.clock()) * 1_000_000;
    let mut denominator = u64::from(htotal) * u64::from(vtotal);
    let flags = mode.flags();

    if flags.contains(ModeFlags::INTERLACE) {
        numerator = numerator.saturating_mul(2);
    }
    if flags.contains(ModeFlags::DBLSCAN) {
        denominator = denominator.saturating_mul(2);
    }
    denominator = denominator.saturating_mul(u64::from(mode.vscan().max(1)));

    let rounded = numerator.saturating_add(denominator / 2) / denominator;
    u32::try_from(rounded).unwrap_or(u32::MAX)
}

/// Discovers connected DRM outputs.
///
/// Each runtime output ID is derived from its DRM device identifier and
/// connector ID. IDs remain stable when connectors are enumerated in a
/// different order and remain unique across different DRM devices, but must
/// not be persisted as physical-monitor identities across device recreation.
///
/// Disconnected connectors and connectors without display modes are skipped.
/// The mode already active on the connector is reused when it matches an
/// advertised timing. Otherwise the preferred mode is selected, falling back
/// to the first available mode when no preferred mode is reported.
pub fn discover_connected_outputs(
    device: &DrmDevice,
) -> Result<Vec<DrmOutputDescriptor>, DrmDiscoveryError> {
    // DRM resource queries use the underlying file descriptor directly.
    // They must not be performed while Smithay has paused the device.
    if !device.is_active() {
        return Err(DrmDiscoveryError::DeviceInactive);
    }

    let device_id = device
        .identity()
        .map_err(|error| DrmDiscoveryError::ResourceQueryFailed(error.to_string()))?
        .device_number();

    let descriptor = device
        .try_clone_session_fd()
        .map_err(|error| DrmDiscoveryError::ResourceQueryFailed(error.to_string()))?;
    let identity = device
        .identity()
        .map_err(|error| DrmDiscoveryError::ResourceQueryFailed(error.to_string()))?;
    let kms_device = LinuxDrmDevice::from_session_descriptor(descriptor, identity);

    let resources = kms_device
        .resource_handles()
        .map_err(|error| DrmDiscoveryError::ResourceQueryFailed(error.to_string()))?;

    let mut descriptors = Vec::new();

    for connector_handle in resources.connectors() {
        let connector_info =
            kms_device
                .get_connector(*connector_handle, true)
                .map_err(|error| DrmDiscoveryError::ConnectorQueryFailed {
                    connector_id: u32::from(*connector_handle),
                    message: error.to_string(),
                })?;

        if connector_info.state() != connector::State::Connected {
            continue;
        }

        let drm_modes = connector_info.modes();

        if drm_modes.is_empty() {
            continue;
        }

        // Preserve the full DRM timing-derived refresh rate. The kernel's
        // integer-Hz convenience accessor would collapse fractional modes.
        let modes = drm_modes
            .iter()
            .map(|mode| {
                let (width, height) = mode.size();

                DrmModeInfo::new(
                    u32::from(width),
                    u32::from(height),
                    mode_refresh_millihz(*mode),
                )
            })
            .collect::<Vec<_>>();

        let native_modes = modes
            .iter()
            .copied()
            .zip(drm_modes.iter().copied())
            .collect();

        let preferred_index = drm_modes
            .iter()
            .position(|mode| mode.mode_type().contains(ModeTypeFlags::PREFERRED))
            .unwrap_or(0);

        // Reuse the timing already driving this connector when the kernel
        // reports an active encoder/CRTC assignment. Starting AureaOS on the
        // preferred timing unconditionally can trigger an avoidable modeset
        // even though the firmware/kernel has already lit the display at a
        // different valid timing.
        let active_mode_index = connector_info
            .current_encoder()
            .and_then(|encoder_handle| kms_device.get_encoder(encoder_handle).ok())
            .and_then(|encoder| encoder.crtc())
            .and_then(|crtc| kms_device.get_crtc(crtc).ok())
            .and_then(|crtc| crtc.mode())
            .and_then(|active_mode| drm_modes.iter().position(|mode| *mode == active_mode));

        let initial_mode_index = active_mode_index.unwrap_or(preferred_index);
        let (current_width, current_height) = drm_modes[initial_mode_index].size();

        let current_mode = DrmModeInfo::new(
            u32::from(current_width),
            u32::from(current_height),
            mode_refresh_millihz(drm_modes[initial_mode_index]),
        );

        let connector_id = u32::from(*connector_handle);
        let output_id = output_id_for_connector(device_id, connector_id);

        let name = format!(
            "{}-{}",
            connector_info.interface().as_str(),
            connector_info.interface_id()
        );

        let edid = read_connector_edid(&kms_device, *connector_handle);
        let connector_name = format!(
            "{}-{}",
            connector_info.interface().as_str(),
            connector_info.interface_id()
        );
        let physical_identity = DrmConnectorIdentity::resolve(
            device.device_path(),
            &connector_name,
            std::path::Path::new("/sys"),
        );

        descriptors.push(
            DrmOutputDescriptor::new(output_id, name, modes, current_mode, 1)
                .with_drm_configuration(*connector_handle, drm_modes[initial_mode_index])
                .with_native_modes(native_modes)
                .with_edid(edid)
                .with_physical_identity(physical_identity),
        );
    }

    Ok(descriptors)
}
