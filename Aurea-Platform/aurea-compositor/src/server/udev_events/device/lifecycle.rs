// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM discovery registration, device opening and session-owned close.

use std::{io, path::PathBuf};

use aurea_drm::DrmDeviceIdentity;
use smithay::backend::drm::DrmNode;

use crate::{drm::device::DrmDevice, gpu::discover_gpu_selection_metadata};

use super::super::super::state::WaylandState;
use super::notifier::{register_device_notifier, remove_device_notifier};
use super::surfaces::initialize_drm_surfaces;
use super::super::outputs::{refresh_device_outputs, remove_device_outputs};

pub(super) fn add_device(state: &mut WaylandState, node: DrmNode, path: PathBuf) -> io::Result<()> {
    if !state.udev_inventory.contains(node) {
        let identity = DrmDeviceIdentity::from_device_number(node.dev_id())
            .ok_or_else(|| io::Error::other("Invalid zero DRM device number"))?;
        let new_registry_entry = state.drm_device_registry.get(identity).is_none();

        if new_registry_entry {
            state
                .drm_device_registry
                .register(identity, path.clone())
                .map_err(io::Error::other)?;
        }

        if state.gpu_manager.get_device(&path).is_none()
            && let Err(error) = state.gpu_manager.register_device(path.clone())
        {
            if new_registry_entry {
                state.drm_device_registry.remove(identity);
            }

            return Err(io::Error::other(error));
        }

        match discover_gpu_selection_metadata(&path) {
            Ok(metadata) => {
                if let Err(error) = state.gpu_manager.set_selection_metadata(&path, metadata) {
                    eprintln!(
                        "AureaOS: unable to store GPU selection metadata for {}: {error}",
                        path.display()
                    );
                }
            }
            Err(error) => {
                eprintln!(
                    "AureaOS: GPU selection hints unavailable for {}: {error}",
                    path.display()
                );
            }
        }

        state.udev_inventory.register(node, path);
        let _ = state.gpu_manager.select_primary_by_policy();
    }

    if state.session_active && !state.drm_devices.contains(node) {
        if state.pending_display_configuration.is_some()
            || !state.smithay_outputs.staged_mode_outputs().is_empty()
        {
            // Do not publish a newly discovered GPU's outputs while a detached
            // display candidate is awaiting VBlank; its eventual commit could
            // otherwise overwrite the newly integrated output inventory.
            state.udev_inventory.queue_change(node);
            return Ok(());
        }
        // Retain the discovery until integration is confirmed. A transient
        // open failure must not silently lose a hotplugged GPU: a later safe
        // DRM event or session activation can retry it.
        state.udev_inventory.queue_change(node);
        open_and_integrate(state, node)?;
        if state.drm_devices.contains(node) {
            state.udev_inventory.forget_change(node);
        }
    }

    Ok(())
}

/// Opens one discovered device, initializes its graphics resources,
/// installs its notifier and registers output globals.
pub(super) fn open_and_integrate(state: &mut WaylandState, node: DrmNode) -> io::Result<()> {
    let Some(path) = state.udev_inventory.path(node) else {
        return Ok(());
    };

    let path = path.clone();

    let Some(session) = state.drm_session.as_mut() else {
        return Ok(());
    };

    let device = match DrmDevice::open(session, &path) {
        Ok(device) => device,
        Err(error) => {
            return Err(io::Error::other(format!(
                "unable to open DRM device {node}: {error}"
            )));
        }
    };

    if device.node().map_err(io::Error::other)? != node {
        return Err(io::Error::other(format!(
            "Opened DRM device identity does not match Udev node {node}"
        )));
    }

    let device_identity = aurea_drm::DrmDeviceIdentity::from_device_number(node.dev_id())
        .ok_or_else(|| io::Error::other("Invalid zero DRM device number"))?;

    state
        .drm_devices
        .register(device)
        .map_err(io::Error::other)?;

    // The per-device route registry is created with the opened session device.
    // It remains allocated through output teardown and is removed only after
    // the libseat registration has been closed successfully.
    state.kms_output_routes.entry(device_identity).or_default();

    if let Err(error) = super::super::super::gbm_lifecycle::register_gbm_device(state, node) {
        eprintln!("AureaOS: GBM unavailable for newly opened DRM device {node}: {error}");
    }

    #[cfg(feature = "gles")]
    {
        super::super::super::gles_lifecycle::initialize_gles_backend(state, node);
        super::super::super::gles_lifecycle::refresh_gles_dmabuf_feedback(state);
    }

    let result = (|| {
        if !state.gbm_devices.contains(node) {
            return Err(io::Error::other(format!(
                "DRM device {node} has no usable GBM allocator"
            )));
        }
        #[cfg(feature = "gles")]
        if !state.gles_backends.contains_key(&node) {
            return Err(io::Error::other(format!(
                "DRM device {node} has no usable Smithay GLES2/EGL renderer"
            )));
        }
        register_device_notifier(state, node)?;
        initialize_drm_surfaces(state, node)?;
        refresh_device_outputs(state, node)
    })();

    if let Err(error) = result {
        // Presenter construction can fail after earlier outputs on this same
        // device were already handed to Smithay. Disable all of them before
        // withdrawing logical outputs or releasing their graphics owners.
        if let Err(disable_error) = state.smithay_outputs.disable_device(node.dev_id()) {
            return Err(io::Error::other(format!(
                "{error}; rollback could not disable Smithay presenters for {node}: {disable_error}; graphics dependencies remain retained"
            )));
        }
        remove_device_outputs(state, node);

        // A failed KMS clear means the kernel may still reference buffers
        // owned by this surface manager. Do not drop the manager or any of
        // its GBM/GLES/DRM dependencies on this rollback path.
        if let Some(surfaces) = state.drm_surfaces.get_mut(&node)
            && let Err(clear_error) = super::super::super::drm_surface_lifecycle::clear_manager(surfaces)
        {
            return Err(io::Error::other(format!(
                "{error}; rollback could not disable KMS surfaces for {node}: {clear_error}; graphics dependencies remain retained"
            )));
        }

        state.drm_surfaces.remove(&node);
        remove_device_notifier(state, node);
        #[cfg(feature = "gles")]
        super::super::super::gles_lifecycle::remove_gles_backend(state, node);
        super::super::super::gbm_lifecycle::remove_gbm_device(state, node);
        close_managed_drm_device(state, node).map_err(io::Error::other)?;
        // Refresh after all resources for the failed integration have been
        // removed, so the active renderer set cannot include this device.
        #[cfg(feature = "gles")]
        super::super::super::gles_lifecycle::refresh_gles_dmabuf_feedback(state);

        return Err(error);
    }

    Ok(())
}

/// Closes a managed DRM FD through libseat after every dependent owner and
/// notifier has been removed. This is required before reopening the same node.
pub(super) fn close_managed_drm_device(
    state: &mut WaylandState,
    node: DrmNode,
) -> Result<(), String> {
    let identity = aurea_drm::DrmDeviceIdentity::from_device_number(node.dev_id())
        .ok_or_else(|| format!("{node}: invalid zero DRM device number during route teardown"))?;

    // A live route means KMS still considers an output attached to this
    // device. Refuse teardown before removing either the device owner or its
    // registry, so the caller can finish scanout detachment and retry.
    if let Some(routes) = state.kms_output_routes.get(&identity)
        && !routes.is_empty()
    {
        return Err(format!(
            "{node}: refusing to close DRM device while {} KMS output route(s) remain registered",
            routes.len()
        ));
    }

    let Some(device) = state.drm_devices.remove(node) else {
        // A stale empty registry must not survive after its device owner has
        // already disappeared.
        state.kms_output_routes.remove(&identity);
        return Ok(());
    };
    let Some(session) = state.drm_session.as_ref() else {
        // Keep ownership recoverable if the session owner is unexpectedly absent.
        state.drm_devices.register(device).map_err(|error| {
            format!("{node}: cannot restore DRM device ownership: {error}")
        })?;
        return Err(format!(
            "libseat session is unavailable while closing {node}"
        ));
    };

    device
        .close(session)
        .map_err(|error| format!("{node}: {error}"))?;

    // Remove the now-empty registry only after libseat confirms close.
    state.kms_output_routes.remove(&identity);
    Ok(())
}

/// Closes a managed DRM FD through libseat after every dependent owner and
/// notifier has been removed. This is required before reopening the same node.
pub(super) fn close_managed_drm_device(
    state: &mut WaylandState,
    node: DrmNode,
) -> Result<(), String> {
    let identity = aurea_drm::DrmDeviceIdentity::from_device_number(node.dev_id())
        .ok_or_else(|| format!("{node}: invalid zero DRM device number during route teardown"))?;

    // A live route means KMS still considers an output attached to this
    // device. Refuse teardown before removing either the device owner or its
    // registry, so the caller can finish scanout detachment and retry.
    if let Some(routes) = state.kms_output_routes.get(&identity)
        && !routes.is_empty()
    {
        return Err(format!(
            "{node}: refusing to close DRM device while {} KMS output route(s) remain registered",
            routes.len()
        ));
    }

    let Some(device) = state.drm_devices.remove(node) else {
        // A stale empty registry must not survive after its device owner has
        // already disappeared.
        state.kms_output_routes.remove(&identity);
        return Ok(());
    };
    let Some(session) = state.drm_session.as_ref() else {
        // Keep ownership recoverable if the session owner is unexpectedly absent.
        state.drm_devices.register(device).map_err(|error| {
            format!("{node}: cannot restore DRM device ownership: {error}")
        })?;
        return Err(format!(
            "libseat session is unavailable while closing {node}"
        ));
    };

    device
        .close(session)
        .map_err(|error| format!("{node}: {error}"))?;

    // Remove the now-empty registry only after libseat confirms close.
    state.kms_output_routes.remove(&identity);
    Ok(())
}
