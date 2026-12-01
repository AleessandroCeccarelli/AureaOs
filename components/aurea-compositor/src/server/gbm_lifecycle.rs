// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! GBM device lifecycle coordination for the Wayland server.

use std::io;

use smithay::backend::drm::DrmNode;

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

    let drm_fd = state
        .drm_devices
        .get(node)
        .map(|device| device.fd().clone())
        .ok_or_else(|| {
            io::Error::other(format!(
                "Cannot initialize GBM: DRM device {node} is not managed"
            ))
        })?;

    state
        .gbm_devices
        .register(node, &drm_fd)
        .map_err(io::Error::other)
}

/// Removes GBM resources associated with one DRM device.
pub(super) fn remove_gbm_device(state: &mut WaylandState, node: DrmNode) {
    state.gbm_devices.remove(node);
}

/// Releases all GBM devices.
pub(super) fn clear_gbm_devices(state: &mut WaylandState) {
    state.gbm_devices.clear();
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

#[cfg(test)]
mod readiness_tests {
    use super::output_presentation_ready;

    #[test]
    fn output_requires_a_local_gbm_presentation_device() {
        assert!(!output_presentation_ready(false));
        assert!(output_presentation_ready(true));
    }
}
