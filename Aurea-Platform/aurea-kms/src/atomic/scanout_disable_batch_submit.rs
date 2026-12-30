// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! One blocking DRM atomic ioctl for a validated multi-CRTC disable.

use std::os::fd::AsFd;

use aurea_drm::{DrmCrtcId, DrmDeviceIdentity};
use drm_sys::{DRM_IOCTL_BASE, DRM_MODE_ATOMIC_ALLOW_MODESET, drm_mode_atomic};
use rustix::ioctl::{Updater, ioctl, opcode};

use crate::LinuxDrmDevice;

use super::scanout_disable::ValidatedScanoutDisableBatchRequest;

/// Evidence that one blocking atomic ioctl completed for every CRTC in a batch.
#[derive(Debug, PartialEq, Eq)]
pub struct KmsScanoutDisableBatchCompletion {
    crtcs: Vec<DrmCrtcId>,
    device_identity: DrmDeviceIdentity,
    device_generation: u64,
}

impl KmsScanoutDisableBatchCompletion {
    pub fn crtcs(&self) -> &[DrmCrtcId] {
        &self.crtcs
    }

    pub const fn device_identity(&self) -> DrmDeviceIdentity {
        self.device_identity
    }

    pub const fn device_generation(&self) -> u64 {
        self.device_generation
    }
}

/// Submits the exact TEST_ONLY-validated batch through one blocking ioctl.
///
/// NONBLOCK and PAGE_FLIP_EVENT are deliberately absent. A successful return
/// is evidence for the entire atomic request, not framebuffer retirement.
pub fn submit_scanout_disable_batch_blocking<F: AsFd>(
    device: &LinuxDrmDevice<F>,
    validated: ValidatedScanoutDisableBatchRequest,
    device_generation: u64,
) -> Result<KmsScanoutDisableBatchCompletion, String> {
    if device.identity() != validated.device_identity() {
        return Err(format!(
            "scanout disable batch descriptor identity mismatch: expected {}, got {}",
            validated.device_identity(),
            device.identity()
        ));
    }
    if device_generation != validated.device_generation() {
        return Err(format!(
            "scanout disable batch generation mismatch: validated {}, submitted {}",
            validated.device_generation(),
            device_generation
        ));
    }
    // Allocate completion evidence before the irreversible ioctl.
    let crtcs = validated.crtcs();
    let request = validated.canonical_request();
    if !validated.validated_request().allows_modeset() {
        return Err("scanout disable batch was not validated with ALLOW_MODESET".into());
    }
    let writes = request.writes();
    if writes.is_empty() || validated.crtcs().is_empty() {
        return Err("validated scanout disable batch is empty".into());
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
            .ok_or_else(|| "DRM atomic batch lost its object grouping".to_string())?;
        *count = count
            .checked_add(1)
            .ok_or_else(|| "DRM atomic batch property count exceeds the UAPI limit".to_string())?;
        properties.push(u32::from(write.property()));
        values.push(u64::from(write.value()));
    }

    let object_count = u32::try_from(objects.len())
        .map_err(|_| "DRM atomic batch object count exceeds the UAPI limit".to_string())?;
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
        return Err("DRM atomic batch arrays are internally inconsistent".into());
    }

    let objects_ptr = u64::try_from(objects.as_mut_ptr() as usize)
        .map_err(|_| "DRM batch object-array pointer does not fit the UAPI".to_string())?;
    let counts_ptr = u64::try_from(property_counts.as_mut_ptr() as usize)
        .map_err(|_| "DRM batch count pointer does not fit the UAPI".to_string())?;
    let properties_ptr = u64::try_from(properties.as_mut_ptr() as usize)
        .map_err(|_| "DRM batch property pointer does not fit the UAPI".to_string())?;
    let values_ptr = u64::try_from(values.as_mut_ptr() as usize)
        .map_err(|_| "DRM batch value pointer does not fit the UAPI".to_string())?;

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

    // SAFETY: the arrays remain alive and unmodified until the blocking ioctl returns.
    let updater = unsafe {
        Updater::<{ opcode::read_write::<drm_mode_atomic>(DRM_IOCTL_BASE, 0xBC) }, _>::new(
            &mut request,
        )
    };
    // SAFETY: the descriptor and all UAPI buffers remain valid for this call.
    unsafe { ioctl(device, updater) }
        .map_err(|error| format!("blocking DRM scanout-disable batch ioctl failed: {error}"))?;

    Ok(KmsScanoutDisableBatchCompletion {
        crtcs,
        device_identity: validated.device_identity(),
        device_generation: validated.device_generation(),
    })
}
