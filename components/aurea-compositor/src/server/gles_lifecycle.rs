// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Smithay GLES2/EGL renderer lifecycle for DRM-owned devices.

use smithay::backend::drm::DrmNode;

use crate::gles::GlesBackend;

use super::state::WaylandState;

/// Initializes one Smithay GLES2/EGL renderer for each opened DRM device.
///
/// Renderer initialization is isolated per device. A missing EGL/GLES path is
/// reported explicitly; it is never silently represented as a working
/// accelerated renderer. The Pixman fallback is installed by the later
/// presentation migration, where its output-buffer path can be validated.
pub(super) fn initialize_gles_backends(state: &mut WaylandState) {
    let nodes = state
        .drm_devices
        .iter()
        .map(|(node, _)| *node)
        .collect::<Vec<_>>();

    for node in nodes {
        initialize_gles_backend(state, node);
    }
}

/// Initializes Smithay GLES2/EGL for one DRM node using a retained DRM fd.
pub(super) fn initialize_gles_backend(state: &mut WaylandState, node: DrmNode) {
    if state.gles_backends.contains_key(&node) {
        return;
    }

    let Some(drm_fd) = state.drm_devices.get(node).map(|device| device.fd().clone()) else {
        tracing::warn!(%node, "AureaOS: cannot initialize GLES; DRM device is not managed");
        return;
    };

    match GlesBackend::new(drm_fd) {
        Ok(backend) => {
            tracing::info!(
                %node,
                software = backend.is_software(),
                "AureaOS: Smithay GLES2/EGL renderer initialized"
            );
            state.gles_backends.insert(node, backend);
        }
        Err(error) => {
            tracing::warn!(%node, %error, "AureaOS: Smithay GLES2/EGL renderer unavailable");
        }
    }
}

/// Releases the renderer only after its DRM-owned KMS surfaces have been
/// cleared or the kernel has confirmed physical device removal.
pub(super) fn remove_gles_backend(state: &mut WaylandState, node: DrmNode) {
    state.gles_backends.remove(&node);
}
