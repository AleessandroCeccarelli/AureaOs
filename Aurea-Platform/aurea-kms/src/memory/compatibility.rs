// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Exact intersection between one KMS plane and one GBM device.

use std::{collections::HashSet, os::fd::OwnedFd};

use gbm::{Device, Format, Modifier};

use crate::routing::PlaneScanoutCapabilities;

use super::gbm::GbmDeviceManagerError;

/// Allocation choices supported by both the selected KMS plane and GBM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GbmScanoutCompatibility {
    pub device: aurea_drm::DrmDeviceIdentity,
    pub plane_id: aurea_drm::DrmPlaneId,
    pub format: Format,
    /// True only when GETPLANE and GBM both accept the format/usage pair.
    pub implicit_supported: bool,
    /// Exact IN_FORMATS pairs also accepted by this GBM device.
    pub explicit_modifiers: Vec<Modifier>,
}

/// Intersects KMS plane declarations with the actual GBM device capabilities.
///
/// The CRTC argument is an index into the current DRM resource ordering, not
/// a CRTC object ID. Explicit modifiers are accepted only from exact
/// (format, modifier) pairs reported by IN_FORMATS and accepted by GBM.
pub(crate) fn intersect_scanout_capabilities(
    device: &Device<OwnedFd>,
    node: aurea_drm::DrmDeviceIdentity,
    plane: &PlaneScanoutCapabilities,
    crtc_index: u32,
    format_raw: u32,
    usage: gbm::BufferObjectFlags,
) -> Result<GbmScanoutCompatibility, GbmDeviceManagerError> {
    if crtc_index >= u32::BITS || plane.possible_crtcs_mask & (1_u32 << crtc_index) == 0 {
        return Err(GbmDeviceManagerError::PlaneCrtcUnsupported {
            node,
            plane: plane.plane_id,
            crtc_index,
        });
    }

    if !usage.contains(gbm::BufferObjectFlags::SCANOUT) {
        return Err(GbmDeviceManagerError::MissingScanoutUsage);
    }

    let format = Format::try_from(format_raw)
        .map_err(|_| GbmDeviceManagerError::InvalidPixelFormat(format_raw))?;

    if !device.is_format_supported(format, usage) {
        return Err(GbmDeviceManagerError::UnsupportedFormatUsage(node));
    }

    let implicit_supported = plane.formats.contains(&format_raw);
    let mut seen = HashSet::new();
    let explicit_modifiers = plane
        .format_modifiers
        .iter()
        .filter_map(|(candidate_format, raw_modifier)| {
            if *candidate_format != format_raw {
                return None;
            }
            let modifier = Modifier::from(*raw_modifier);
            if modifier == Modifier::Invalid
                || !device
                    .format_modifier_plane_count(format, modifier)
                    .is_some_and(|plane_count| plane_count > 0)
                || !seen.insert(modifier)
            {
                return None;
            }
            Some(modifier)
        })
        .collect();

    Ok(GbmScanoutCompatibility {
        device: node,
        plane_id: plane.plane_id,
        format,
        implicit_supported,
        explicit_modifiers,
    })
}
