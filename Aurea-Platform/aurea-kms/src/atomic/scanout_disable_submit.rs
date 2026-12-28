// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Blocking DRM atomic submission for confirmed physical scanout disable.

use std::os::fd::AsFd;

use drm_sys::{DRM_IOCTL_BASE, DRM_MODE_ATOMIC_ALLOW_MODESET, drm_mode_atomic};
use rustix::ioctl::{Updater, ioctl, opcode};

use crate::LinuxDrmDevice;
use aurea_drm::DrmDeviceIdentity;

use super::scanout_disable::ValidatedScanoutDisableRequest;

/// Completion evidence returned only after the blocking atomic ioctl succeeds.
///
/// The Linux DRM UAPI defines the non-NONBLOCK atomic ioctl as waiting for the
/// requested changes to be applied. This is intentionally separate from
/// page-flip event routing: disabling the CRTC must not depend on an event from
/// the CRTC being disabled.
#[derive(Debug, PartialEq, Eq)]
pub struct KmsScanoutDisableCompletion {
    crtc_id: u32,
    device_identity: DrmDeviceIdentity,
    device_generation: u64,
}

impl KmsScanoutDisableCompletion {
    /// Returns the physical CRTC whose blocking disable ioctl completed.
    pub const fn crtc_id(&self) -> u32 {
        self.crtc_id
    }

    /// Kernel DRM identity for which the blocking disable was submitted.
    pub const fn device_identity(&self) -> DrmDeviceIdentity {
        self.device_identity
    }

    /// Device generation for which the blocking disable was submitted.
    pub const fn device_generation(&self) -> u64 {
        self.device_generation
    }
}

/// Submits a TEST_ONLY-validated physical disable as a blocking atomic commit.
///
/// No NONBLOCK or PAGE_FLIP_EVENT flag is set. A successful return is the
/// kernel UAPI completion boundary for this blocking operation. This function
/// does not detach KMS lifecycle ownership or retire any framebuffer itself;
/// the caller must still correlate the exact target generation and perform
/// the ordered lifecycle transition.
pub fn submit_scanout_disable_blocking<F: AsFd>(
    device: &LinuxDrmDevice<F>,
    validated: ValidatedScanoutDisableRequest,
    device_generation: u64,
) -> Result<KmsScanoutDisableCompletion, String> {
    let request = validated.validated_request();
    if device.identity() != validated.device_identity() {
        return Err(format!(
            "scanout disable descriptor identity mismatch: expected {}, got {}",
            validated.device_identity(),
            device.identity()
        ));
    }
    if device_generation != validated.device_generation() {
        return Err(format!(
            "scanout disable generation mismatch: validated {}, submitted {}",
            validated.device_generation(),
            device_generation
        ));
    }
    if !request.allows_modeset() {
        return Err("scanout disable request was not validated with ALLOW_MODESET".into());
    }
    let writes = request.canonical_request().writes();
    if writes.is_empty() {
        return Err("validated scanout disable unexpectedly contains no writes".into());
    }

    let mut objects = Vec::<u32>::new();
    let mut property_counts = Vec::<u32>::new();
    let mut properties = Vec::<u32>::with_capacity(writes.len());
    let mut values = Vec::<u64>::with_capacity(writes.len());

    for write in writes {
        let object_id = u32::from(write.object_id());
        if objects.last().copied() != Some(object_id) {
            objects.push(object_id);
            property_counts.push(0);
        }
        let count = property_counts
            .last_mut()
            .ok_or_else(|| "DRM atomic property grouping lost its object".to_string())?;
        *count = count
            .checked_add(1)
            .ok_or_else(|| "DRM atomic property count exceeds the UAPI limit".to_string())?;
        properties.push(u32::from(write.property()));
        values.push(u64::from(write.value()));
    }

    let object_count = u32::try_from(objects.len())
        .map_err(|_| "DRM atomic object count exceeds the UAPI limit".to_string())?;
    if object_count == 0
        || property_counts.len() != objects.len()
        || properties.len() != values.len()
        || properties.len() != writes.len()
        || property_counts
            .iter()
            .map(|count| *count as usize)
            .sum::<usize>()
            != properties.len()
    {
        return Err("DRM atomic property arrays are internally inconsistent".into());
    }

    let objects_ptr = u64::try_from(objects.as_mut_ptr() as usize)
        .map_err(|_| "DRM object-array pointer does not fit the UAPI".to_string())?;
    let counts_ptr = u64::try_from(property_counts.as_mut_ptr() as usize)
        .map_err(|_| "DRM property-count pointer does not fit the UAPI".to_string())?;
    let properties_ptr = u64::try_from(properties.as_mut_ptr() as usize)
        .map_err(|_| "DRM property-array pointer does not fit the UAPI".to_string())?;
    let values_ptr = u64::try_from(values.as_mut_ptr() as usize)
        .map_err(|_| "DRM value-array pointer does not fit the UAPI".to_string())?;

    // Deliberately omit DRM_MODE_ATOMIC_NONBLOCK and DRM_MODE_PAGE_FLIP_EVENT.
    let mut request = drm_mode_atomic {
        flags: DRM_MODE_ATOMIC_ALLOW_MODESET,
        count_objs: object_count,
        objs_ptr: objects_ptr,
        count_props_ptr: counts_ptr,
        props_ptr: properties_ptr,
        prop_values_ptr: values_ptr,
        reserved: 0,
        user_data: 0,
    };

    // SAFETY: opcode matches DRM_IOCTL_MODE_ATOMIC and all arrays remain alive
    // and immutable until the blocking ioctl returns.
    let updater = unsafe {
        Updater::<{ opcode::read_write::<drm_mode_atomic>(DRM_IOCTL_BASE, 0xBC) }, _>::new(
            &mut request,
        )
    };
    // SAFETY: the borrowed descriptor and UAPI buffers remain valid here.
    unsafe { ioctl(device, updater) }
        .map_err(|error| format!("blocking DRM scanout-disable ioctl failed: {error}"))?;

    Ok(KmsScanoutDisableCompletion {
        crtc_id: validated.crtc().raw(),
        device_identity: validated.device_identity(),
        device_generation: validated.device_generation(),
    })
}
