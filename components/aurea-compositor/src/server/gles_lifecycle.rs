// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Smithay GLES2/EGL renderer lifecycle for DRM-owned devices.

use smithay::{
    backend::{allocator::format::FormatSet, drm::DrmNode},
    wayland::dmabuf::DmabufFeedbackBuilder,
};

use crate::gles::GlesBackend;

use super::state::WaylandState;

/// Initializes one Smithay GLES2/EGL renderer for each opened DRM device.
///
/// Renderer initialization is isolated per device. A missing EGL/GLES path is
/// reported explicitly; it is never silently represented as a working
/// accelerated renderer. Pixman is not initialized here: its software render
/// and DRM/KMS presentation path must be integrated and validated separately
/// before AureaOS can advertise it as a supported fallback.
pub(super) fn initialize_gles_backends(state: &mut WaylandState) {
    let nodes = state
        .drm_devices
        .iter()
        .map(|(node, _)| *node)
        .collect::<Vec<_>>();

    for node in nodes {
        initialize_gles_backend(state, node);
    }
    refresh_gles_dmabuf_feedback(state);
}

/// Initializes Smithay GLES2/EGL for one DRM node using a retained DRM fd.
pub(super) fn initialize_gles_backend(state: &mut WaylandState, node: DrmNode) -> bool {
    if state.gles_backends.contains_key(&node) {
        return true;
    }

    let Some(gbm) = state.gbm_devices.get(node).cloned() else {
        tracing::warn!(
            %node,
            "AureaOS: cannot initialize GLES; device-owned GBM allocator is unavailable"
        );
        return false;
    };

    match GlesBackend::new(gbm) {
        Ok(backend) => {
            tracing::info!(
                %node,
                "AureaOS: Smithay GLES2/EGL renderer initialized"
            );
            state.gles_backends.insert(node, backend);
            true
        }
        Err(error) => {
            tracing::warn!(%node, %error, "AureaOS: Smithay GLES2/EGL renderer unavailable");
            false
        }
    }
}

/// Publishes format/modifier pairs supported by the selected primary GLES renderer.
pub(super) fn refresh_gles_dmabuf_feedback(state: &mut WaylandState) {
    let main_device = state
        .gpu_manager
        .primary_device()
        .and_then(|primary| {
            state
                .udev_device_ids
                .iter()
                .find(|(_, path)| path == primary.path())
                .map(|(node, _)| node.dev_id())
        })
        .or_else(|| state.compositor.dmabuf_main_device());

    let Some(main_device) = main_device else {
        state.compositor.clear_dmabuf_formats();
        tracing::warn!("AureaOS: linux-dmabuf feedback unavailable; no DRM identity");
        return;
    };

    // The default linux-dmabuf feedback describes the main device. Intersecting
    // formats across every GPU incorrectly hides valid formats when a secondary
    // renderer has a narrower import set; secondary-device compatibility belongs
    // in device-specific feedback tranches, not in the primary-device list.
    let Some(backend) = state
        .gles_backends
        .iter()
        .find(|(node, _)| node.dev_id() == main_device)
        .map(|(_, backend)| backend)
    else {
        state.compositor.clear_dmabuf_formats();
        tracing::warn!(
            device = main_device,
            "AureaOS: linux-dmabuf feedback unavailable; primary GLES renderer is not active"
        );
        return;
    };

    let formats: FormatSet = backend.dmabuf_formats();
    let import_renderer = backend.renderer_weak();
    if formats.iter().next().is_none() {
        state.compositor.clear_dmabuf_formats();
        tracing::info!(
            "AureaOS: linux-dmabuf disabled; primary GLES renderer exposes no import formats"
        );
        return;
    }

    let feedback = match DmabufFeedbackBuilder::new(main_device, formats.iter().cloned()).build() {
        Ok(feedback) => feedback,
        Err(error) => {
            state.compositor.clear_dmabuf_formats();
            tracing::warn!(%error, "AureaOS: unable to build GLES linux-dmabuf feedback");
            return;
        }
    };
    let display_handle = state.display.handle();
    state
        .compositor
        .initialize_dmabuf_global(
            &display_handle,
            formats,
            feedback,
            main_device,
            import_renderer,
        );
}

/// Releases the renderer only after its DRM-owned KMS surfaces have been
/// cleared or the kernel has confirmed physical device removal.
pub(super) fn remove_gles_backend(state: &mut WaylandState, node: DrmNode) {
    state.gles_backends.remove(&node);
}
