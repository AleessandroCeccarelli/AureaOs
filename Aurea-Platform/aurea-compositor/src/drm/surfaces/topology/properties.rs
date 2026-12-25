// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-object atomic property discovery for a physical output route.

use aurea_kms::{DrmPropertyDescriptor, resolve_atomic_property, scan_object_properties};
use drm::control::{connector, crtc, Device as DrmControlDevice};

/// Atomic properties required to attach a connector and activate a CRTC.
///
/// IDs are observations scoped to this opened DRM descriptor and object
/// generation. Callers must discard this record after device reactivation or
/// connector/CRTC rediscovery.
#[derive(Debug, Clone, Copy)]
pub(super) struct AtomicOutputProperties {
    pub(super) connector_crtc_id: u32,
    pub(super) crtc_mode_id: u32,
    pub(super) crtc_active: u32,
}

/// Resolves the connector/CRTC atomic properties without changing hardware.
///
/// Missing or non-atomic properties are reported as unavailable rather than
/// blocking the transitional presenter. The native atomic path must require
/// this complete set before attempting a modeset.
pub(super) fn discover_atomic_output_properties<D: DrmControlDevice>(
    device: &D,
    connector: connector::Handle,
    crtc: crtc::Handle,
) -> Result<Option<AtomicOutputProperties>, String> {
    let connector_id = u32::from(connector);
    let crtc_id = u32::from(crtc);
    let connector_properties: Vec<DrmPropertyDescriptor> =
        scan_object_properties(device, connector, connector_id)
            .map_err(|error| error.to_string())?;
    let crtc_properties: Vec<DrmPropertyDescriptor> =
        scan_object_properties(device, crtc, crtc_id)
            .map_err(|error| error.to_string())?;

    let resolved = (|| {
        Some(AtomicOutputProperties {
            connector_crtc_id: resolve_atomic_property(
                connector_id, &connector_properties, "CRTC_ID",
            ).ok()?,
            crtc_mode_id: resolve_atomic_property(
                crtc_id, &crtc_properties, "MODE_ID",
            ).ok()?,
            crtc_active: resolve_atomic_property(
                crtc_id, &crtc_properties, "ACTIVE",
            ).ok()?,
        })
    })();
    Ok(resolved)
}
