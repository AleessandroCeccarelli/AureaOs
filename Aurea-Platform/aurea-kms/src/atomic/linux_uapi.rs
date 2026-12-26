// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Rust-native Linux DRM atomic ioctl carrying AureaOS submission identity.

use std::os::fd::AsFd;

use drm_sys::{
    DRM_IOCTL_BASE, DRM_MODE_ATOMIC_ALLOW_MODESET, DRM_MODE_ATOMIC_NONBLOCK,
    DRM_MODE_PAGE_FLIP_EVENT, drm_mode_atomic,
};
use rustix::ioctl::{Updater, ioctl, opcode};

use crate::{KmsSubmissionToken, ValidatedAtomicRequest};

/// Submits the exact property writes that passed TEST_ONLY with a kernel-echoed
/// opaque event token.
///
/// The descriptor is borrowed from the caller; this function never opens or
/// duplicates a DRM device. The token must be unique for the lifetime of every
/// event that could still arrive from this device event stream.
///
/// A successful return means the kernel accepted the nonblocking request. It
/// does not mean that scanout completed; the matching flip-complete event must
/// still be decoded and correlated before any framebuffer lease is retired.
pub fn submit_atomic_request_with_token<D: AsFd>(
    device: &D,
    validated: ValidatedAtomicRequest,
    token: KmsSubmissionToken,
) -> Result<KmsSubmissionToken, String> {
    let writes = validated.canonical_request().writes();
    if writes.is_empty() {
        return Err("validated DRM atomic request unexpectedly contains no writes".into());
    }

    // AureaAtomicRequest is already sorted by (object ID, property ID), so
    // adjacent writes for one object form one contiguous kernel property group.
    let mut objects = Vec::<u32>::new();
    let mut property_counts = Vec::<u32>::new();
    let mut properties = Vec::<u32>::with_capacity(writes.len());
    let mut values = Vec::<u64>::with_capacity(writes.len());

    for write in writes {
        let object_id = u32::from(write.object_id());
        let property_id = u32::from(write.property());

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

        properties.push(property_id);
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

    // drm_mode_atomic stores userspace pointers as __u64. Convert explicitly
    // rather than silently truncating on a platform with wider pointers.
    let objects_ptr = u64::try_from(objects.as_mut_ptr() as usize)
        .map_err(|_| "DRM object-array pointer does not fit the UAPI".to_string())?;
    let counts_ptr = u64::try_from(property_counts.as_mut_ptr() as usize)
        .map_err(|_| "DRM property-count pointer does not fit the UAPI".to_string())?;
    let properties_ptr = u64::try_from(properties.as_mut_ptr() as usize)
        .map_err(|_| "DRM property-array pointer does not fit the UAPI".to_string())?;
    let values_ptr = u64::try_from(values.as_mut_ptr() as usize)
        .map_err(|_| "DRM value-array pointer does not fit the UAPI".to_string())?;

    let mut flags = DRM_MODE_ATOMIC_NONBLOCK | DRM_MODE_PAGE_FLIP_EVENT;
    if validated.allows_modeset() {
        flags |= DRM_MODE_ATOMIC_ALLOW_MODESET;
    }

    let mut request = drm_mode_atomic {
        flags,
        count_objs: object_count,
        objs_ptr: objects_ptr,
        count_props_ptr: counts_ptr,
        props_ptr: properties_ptr,
        prop_values_ptr: values_ptr,
        reserved: 0,
        user_data: token.raw(),
    };

    // The ioctl number is DRM_IOWR('d', 0xBC, struct drm_mode_atomic).
    // Updater is the reviewed Rustix abstraction for an in/out UAPI structure.
    // SAFETY: the opcode encodes the exact drm-sys C-layout structure; all
    // pointed-to arrays remain alive and unmodified until ioctl returns; their
    // counts and grouping match the Linux DRM atomic UAPI contract.
    let updater = unsafe {
        Updater::<{ opcode::read_write::<drm_mode_atomic>(DRM_IOCTL_BASE, 0xBC) }, _>::new(
            &mut request,
        )
    };

    // SAFETY: descriptor is a valid borrowed DRM fd supplied by Aurea Session;
    // request layout/opcode and pointed-to memory are described above.
    unsafe { ioctl(device, updater) }
        .map_err(|error| format!("DRM atomic ioctl rejected submission: {error}"))?;

    Ok(token)
}
