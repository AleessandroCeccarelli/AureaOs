// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! GBM device lifecycle coordination for the Wayland server.

use std::io;

use smithay::backend::drm::DrmNode;
use aurea_drm::DrmDeviceIdentity;
use aurea_kms::DrmDeviceResource;

use super::state::WaylandState;

/// Initializes GBM for every currently opened DRM device.
///
/// Initialization failures are isolated to the affected device.
pub(super) fn initialize_gbm_devices(state: &mut WaylandState) {
    let nodes = state
        .drm_devices
        .iter()
        .map(|(node, _)| *node)
        .collect::<Vec<_>>();

    for node in nodes {
        if let Err(error) = register_gbm_device(state, node) {
            eprintln!("AureaOS: GBM initialization unavailable for DRM device {node}: {error}");
        }
    }
}

/// Initializes GBM for one opened DRM device.
pub(super) fn register_gbm_device(state: &mut WaylandState, node: DrmNode) -> io::Result<()> {
    if state.gbm_devices.contains(node) {
        return Ok(());
    }

    let device = state
        .drm_devices
        .get(node)
        .ok_or_else(|| {
            io::Error::other(format!(
                "Cannot initialize GBM: DRM device {node} is not managed"
            ))
        })?;
    let identity = device.identity().map_err(io::Error::other)?;
    let drm_fd = device.try_clone_session_fd().map_err(io::Error::other)?;

    state
        .gbm_devices
        .register(identity, &drm_fd)
        .map_err(io::Error::other)?;

    // The device lifecycle lease is acquired only after GBM has successfully
    // created and registered its descriptor-owning device. If admission fails,
    // undo the GBM registration before returning so no untracked owner remains.
    let Some(device) = state.drm_devices.get_mut(node) else {
        state.gbm_devices.remove(identity);
        return Err(io::Error::other(
            "DRM device disappeared during GBM registration",
        ));
    };
    let lease_result = device.acquire_resource(DrmDeviceResource::GbmAllocator);
    if let Err(error) = lease_result {
        state.gbm_devices.remove(identity);
        return Err(io::Error::other(error));
    }

    Ok(())
}

/// Resolves the canonical AureaOS identity for a transitional DRM node.
fn identity_for_node(state: &WaylandState, node: DrmNode) -> Option<aurea_drm::DrmDeviceIdentity> {
    state.drm_devices.get(node)?.identity().ok()
}

/// Returns whether GBM is registered for the opened DRM device.
pub(super) fn has_gbm_device(state: &WaylandState, node: DrmNode) -> bool {
    identity_for_node(state, node).is_some_and(|identity| state.gbm_devices.contains(identity))
}

/// Borrows the GBM device associated with an opened DRM device.
pub(super) fn gbm_device(
    state: &WaylandState,
    node: DrmNode,
) -> Option<&gbm::Device<std::os::fd::OwnedFd>> {
    let identity = identity_for_node(state, node)?;
    state.gbm_devices.get(identity)
}

/// Removes GBM resources associated with one DRM device.
pub(super) fn remove_gbm_device(state: &mut WaylandState, node: DrmNode) {
    let Some(identity) = state
        .drm_devices
        .get(node)
        .and_then(|device| device.identity().ok())
    else {
        return;
    };

    // Destroy the GBM owner before releasing its lifecycle lease. A failed
    // lookup/release is surfaced through the caller's device-close gate.
    if state.gbm_devices.remove(identity)
        && let Some(device) = state.drm_devices.get_mut(node)
        && let Err(error) = device.release_resource(DrmDeviceResource::GbmAllocator)
    {
        tracing::error!(%node, %error, "AureaOS: failed to release GBM lifecycle lease");
    }
}

/// Releases all GBM devices.
pub(super) fn clear_gbm_devices(state: &mut WaylandState) {
    let identities = state
        .gbm_devices
        .iter()
        .map(|(identity, _)| *identity)
        .collect::<Vec<_>>();

    for identity in identities {
        if !state.gbm_devices.remove(identity) {
            continue;
        }

        if let Some((_, device)) = state
            .drm_devices
            .iter_mut()
            .find(|(_, device)| device.identity().ok() == Some(identity))
            && let Err(error) = device.release_resource(DrmDeviceResource::GbmAllocator)
        {
            tracing::error!(%identity, %error, "AureaOS: failed to release GBM lifecycle lease during bulk teardown");
        }
    }
}

/// Returns whether a DRM device can own and present native KMS outputs.
///
/// The active Smithay GLES presenter allocates its swapchain from the GBM
/// device associated with the same DRM node. A GBM device is therefore a
/// necessary presentation prerequisite; this check does not claim that EGL,
/// GLES, a compatible plane format, or a usable connector has been validated.
pub(super) fn output_presentation_ready(gbm_available: bool) -> bool {
    gbm_available
}
