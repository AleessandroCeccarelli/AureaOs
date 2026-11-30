// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM device open, graphics initialization and hotplug lifecycle.

use std::{io, path::PathBuf};

use smithay::backend::drm::DrmNode;

use crate::{drm::device::DrmDevice, gpu::discover_gpu_selection_metadata};

use super::{
    super::state::WaylandState,
    outputs::{refresh_device_outputs, remove_device_outputs, restore_before_publish},
    tracking::{
        forget_changed_device, forget_device, queue_changed_device, take_notifier_token,
        track_device,
    },
};

/// Registers discovery metadata once, then integrates the opened device if the
/// seat is active. Open failures are non-fatal so unrelated GPUs keep running.

/// Processes DRM notifier events through one shared presentation lifecycle.
///
/// Startup and hot-plug registration both use this handler so VBlank
/// completion, buffer retirement, and device errors follow identical paths.
pub(in crate::server) fn handle_drm_event(
    state: &mut WaylandState,
    node: DrmNode,
    event: smithay::backend::drm::DrmEvent,
) {
    match event {
        smithay::backend::drm::DrmEvent::VBlank(crtc) => {
            // A Smithay presenter owns its own swapchain lifecycle. Route the
            // matching CRTC event there first; legacy retirement remains active
            // only for outputs that have not completed the presenter handoff.
            match state.smithay_outputs.on_vblank(node, crtc) {
                Ok(true) => return,
                Ok(false) if state.smithay_outputs.owns_crtc(node, crtc) => return,
                Ok(false) => {}
                Err(error) => {
                    state.error = Some(io::Error::other(format!(
                        "Smithay GLES presentation completion failed for {node}, CRTC {crtc:?}: {error}"
                    )));
                    return;
                }
            }

            if let Some(surfaces) = state.drm_surfaces.get_mut(&node) {
                match surfaces.on_cpu_vblank(node, crtc) {
                    Ok(Some(released)) => {
                        if let Some(Err(error)) = surfaces.retire_released_cpu_frame(crtc, released)
                        {
                            eprintln!(
                                "AureaOS: failed to retire released CPU scanout frame on {node}: {error}"
                            );
                        }
                    }
                    Ok(None) => match surfaces.on_vblank(node, crtc) {
                        Ok(Some(released)) => {
                            if let Some(Err(error)) = surfaces.retire_released_frame(crtc, released)
                            {
                                eprintln!(
                                    "AureaOS: failed to reacquire released Vulkan scanout frame on {node}: {error}"
                                );
                            }
                        }
                        Ok(None) => {}
                        Err(error) => eprintln!(
                            "AureaOS: DRM presentation completion failed for {node}: {error}"
                        ),
                    },
                    Err(error) => eprintln!(
                        "AureaOS: CPU KMS presentation completion failed for {node}: {error}"
                    ),
                }
            }
        }
        smithay::backend::drm::DrmEvent::Error(error) => {
            state.error = Some(io::Error::other(format!("DRM device {node}: {error}")));
        }
    }
}

pub(super) fn add_device(state: &mut WaylandState, node: DrmNode, path: PathBuf) -> io::Result<()> {
    if !state
        .udev_device_ids
        .iter()
        .any(|(known, _)| *known == node)
    {
        let new_registry_entry = state.drm_device_registry.get(node).is_none();

        if new_registry_entry {
            state
                .drm_device_registry
                .register(node, path.clone())
                .map_err(io::Error::other)?;
        }

        if state.gpu_manager.get_device(&path).is_none() {
            if let Err(error) = state.gpu_manager.register_device(path.clone()) {
                if new_registry_entry {
                    state.drm_device_registry.remove(node);
                }

                return Err(io::Error::other(error));
            }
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

        track_device(&mut state.udev_device_ids, node, path);
    }

    if state.session_active && !state.drm_devices.contains(node) {
        open_and_integrate(state, node)?;
    }

    Ok(())
}

/// Opens one discovered device, initializes its graphics resources,
/// installs its notifier and registers output globals.
pub(super) fn open_and_integrate(state: &mut WaylandState, node: DrmNode) -> io::Result<()> {
    let Some((_, path)) = state
        .udev_device_ids
        .iter()
        .find(|(known, _)| *known == node)
    else {
        return Ok(());
    };

    let path = path.clone();

    let Some(session) = state.drm_session.as_mut() else {
        return Ok(());
    };

    let device = match DrmDevice::open(session, &path) {
        Ok(device) => device,
        Err(error) => {
            eprintln!("AureaOS: unable to open DRM device {node}: {error}");
            return Ok(());
        }
    };

    if device.node().map_err(io::Error::other)? != node {
        return Err(io::Error::other(format!(
            "Opened DRM device identity does not match Udev node {node}"
        )));
    }

    state
        .drm_devices
        .register(device)
        .map_err(io::Error::other)?;

    if let Err(error) = super::super::gbm_lifecycle::register_gbm_device(state, node) {
        eprintln!("AureaOS: GBM unavailable for newly opened DRM device {node}: {error}");
    }

    #[cfg(feature = "gles")]
    {
        super::super::gles_lifecycle::initialize_gles_backend(state, node);
        super::super::gles_lifecycle::refresh_gles_dmabuf_feedback(state);
    }

    super::super::vulkan_lifecycle::initialize_vulkan_backend(state, node);

    let result = (|| {
        if !state.gbm_devices.contains(node) {
            return Err(io::Error::other(format!(
                "DRM device {node} has no usable GBM allocator"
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
        if let Err(disable_error) = state.smithay_outputs.disable_device(node.dev_id() as u64) {
            return Err(io::Error::other(format!(
                "{error}; rollback could not disable Smithay presenters for {node}: {disable_error}; graphics dependencies remain retained"
            )));
        }
        remove_device_outputs(state, node);

        // A failed KMS clear means the kernel may still reference buffers
        // owned by this surface manager. Do not drop the manager or any of
        // its GBM/Vulkan/DRM dependencies on this rollback path.
        if let Some(surfaces) = state.drm_surfaces.get_mut(&node) {
            if let Err(clear_error) = surfaces.clear() {
                return Err(io::Error::other(format!(
                    "{error}; rollback could not disable KMS surfaces for {node}: {clear_error}; graphics dependencies remain retained"
                )));
            }
        }

        state.drm_surfaces.remove(&node);
        remove_device_notifier(state, node);
        #[cfg(feature = "gles")]
        super::super::gles_lifecycle::remove_gles_backend(state, node);
        super::super::gbm_lifecycle::remove_gbm_device(state, node);
        state.vulkan_backends.remove(&node);
        state.drm_devices.remove(node);
        // Refresh after all resources for the failed integration have been
        // removed, so the active renderer set cannot include this device.
        #[cfg(feature = "gles")]
        super::super::gles_lifecycle::refresh_gles_dmabuf_feedback(state);

        return Err(error);
    }

    Ok(())
}

pub(super) fn initialize_drm_surfaces(state: &mut WaylandState, node: DrmNode) -> io::Result<()> {
    // A connector/mode refresh invalidates the old per-output swapchains.
    // First disable every Smithay-owned KMS plane while this DRM device is
    // still active. If any disable fails, retain every presenter and its
    // graphics dependencies rather than dropping buffers that may still scan out.
    let device_id = node.dev_id() as u64;
    state
        .smithay_outputs
        .disable_device(device_id)
        .map_err(|error| {
            io::Error::other(format!(
                "cannot refresh DRM surfaces for {node}; Smithay presenters remain owned: {error}"
            ))
        })?;
    state.smithay_outputs.remove_device(device_id);

    if !super::super::gbm_lifecycle::output_presentation_ready(state.gbm_devices.contains(node)) {
        return Err(io::Error::other(format!(
            "DRM device {node} has no usable GBM presentation device"
        )));
    }

    // Never drop an existing manager until every KMS surface was disabled.
    if let Some(existing) = state.drm_surfaces.get_mut(&node) {
        existing.clear().map_err(|error| {
            io::Error::other(format!(
                "cannot replace DRM surfaces for {node}; previous surfaces remain owned: {error}"
            ))
        })?;
    }
    state.drm_surfaces.remove(&node);

    let initialization = {
        let Some(device) = state.drm_devices.get_mut(node) else {
            return Err(io::Error::other(format!(
                "DRM device {node} disappeared during surface initialization"
            )));
        };
        crate::drm::surfaces::DrmSurfaceManager::initialize(device)
    };

    let manager = match initialization {
        Ok(manager) => manager,
        Err(failure) => {
            let (partial_manager, cause) = failure.into_parts();
            state.drm_surfaces.insert(node, partial_manager);
            return Err(io::Error::other(cause.to_string()));
        }
    };

    state.drm_surfaces.insert(node, manager);
    state.compositor.request_all_output_frames();
    Ok(())
}

fn register_device_notifier(state: &mut WaylandState, node: DrmNode) -> io::Result<()> {
    if state.drm_notifiers.contains_key(&node) {
        return Ok(());
    }

    let handle = state
        .loop_handle
        .clone()
        .ok_or_else(|| io::Error::other("Calloop handle is unavailable"))?;

    let notifier = state
        .drm_devices
        .get_mut(node)
        .ok_or_else(|| io::Error::other(format!("DRM device {node} is not managed")))?
        .take_notifier()
        .map_err(io::Error::other)?;

    let token = handle
        .insert_source(notifier, move |event, _, state| {
            handle_drm_event(state, node, event);
        })
        .map_err(io::Error::other)?;

    state.drm_notifiers.insert(node, token);

    Ok(())
}

fn remove_device_notifier(state: &mut WaylandState, node: DrmNode) {
    if let (Some(token), Some(handle)) = (
        take_notifier_token(&mut state.drm_notifiers, &node),
        state.loop_handle.as_ref(),
    ) {
        handle.remove(token);
    }
}

pub(super) fn changed_device(state: &mut WaylandState, node: DrmNode) -> io::Result<()> {
    if !state
        .udev_device_ids
        .iter()
        .any(|(known, _)| *known == node)
    {
        return Ok(());
    }

    queue_changed_device(&mut state.udev_changed_devices, node);

    if state.session_active {
        if state.drm_devices.contains(node) {
            let restore_result = restore_before_publish(
                state,
                |state| initialize_drm_surfaces(state, node),
                |state| refresh_device_outputs(state, node),
            );

            if let Err(error) = restore_result {
                // Keep the existing output/presenter ownership intact on a
                // failed refresh. In particular, a failed Smithay KMS disable
                // must never be followed by dropping the presenter through
                // remove_device_outputs().
                return Err(error);
            }

            forget_changed_device(&mut state.udev_changed_devices, node);
        } else {
            open_and_integrate(state, node)?;

            if state.drm_devices.contains(node) {
                forget_changed_device(&mut state.udev_changed_devices, node);
            }
        }
    }

    Ok(())
}

pub(super) fn remove_device(state: &mut WaylandState, node: DrmNode) -> io::Result<()> {
    remove_device_outputs(state, node);

    // This path runs only after Udev has confirmed device removal. The
    // kernel has detached the DRM device and torn down its KMS state, so do
    // not issue further KMS ioctls against the unplugged device. Release
    // userspace scanout references first, then their GBM/Vulkan/DRM owners.
    remove_device_notifier(state, node);
    if let Some(surfaces) = state.drm_surfaces.get_mut(&node) {
        surfaces.release_after_device_removal();
    }
    state.drm_surfaces.remove(&node);

    // Release GBM resources before removing the DRM device they depend on.
    #[cfg(feature = "gles")]
    super::super::gles_lifecycle::remove_gles_backend(state, node);
    super::super::gbm_lifecycle::remove_gbm_device(state, node);

    state.vulkan_backends.remove(&node);
    state.drm_devices.remove(node);
    state.drm_device_registry.remove(node);

    forget_changed_device(&mut state.udev_changed_devices, node);

    if let Some(path) = forget_device(&mut state.udev_device_ids, node) {
        if !state
            .udev_device_ids
            .iter()
            .any(|(_, remaining)| remaining == &path)
        {
            state.gpu_manager.remove_device(&path);
            state.gpu_manager.select_primary_by_policy();
        }
    }

    // Recompute feedback only after the GPU policy has selected its new
    // primary device. Refreshing before this point can still resolve the
    // unplugged GPU as primary and leave the old feedback published.
    #[cfg(feature = "gles")]
    super::super::gles_lifecycle::refresh_gles_dmabuf_feedback(state);

    Ok(())
}
