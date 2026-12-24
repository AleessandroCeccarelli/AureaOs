// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM device open, graphics initialization and hotplug lifecycle.

use std::{io, path::PathBuf};

use aurea_drm::DrmDeviceIdentity;
use aurea_kms::{create_event_source, receive_kernel_events, KmsKernelEvent};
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

/// Retries invalidated KMS recovery whenever a DRM notifier provides a safe point.
fn retry_invalidated_kms_batch(state: &mut WaylandState) -> bool {
    match state.smithay_outputs.retry_invalidated_mode_batch() {
        Ok(true) => {
            super::super::display_configuration::discard_invalidated_if_rolled_back(state);
            true
        }
        Ok(false) => false,
        Err(error) => {
            state.error = Some(io::Error::other(format!(
                "KMS transaction recovery after DRM VBlank failed: {error}"
            )));
            false
        }
    }
}

/// Retries connector refreshes that previously failed while KMS ownership was
/// transitioning. A refresh may replace presenters only after every staged
/// mode transaction has either completed or been rolled back.
fn retry_queued_device_changes(state: &mut WaylandState) {
    if !state.session_active
        || state.pending_display_configuration.is_some()
        || !state.smithay_outputs.staged_mode_outputs().is_empty()
    {
        return;
    }

    let pending = std::mem::take(&mut state.udev_changed_devices);
    for node in pending {
        if !state.drm_devices.contains(node) {
            // A newly discovered GPU has no GLES renderer yet. Integrate it
            // first so open_and_integrate can establish GBM and EGL/GLES;
            // checking renderer readiness before this branch would keep every
            // deferred new device in the queue forever.
            if !state
                .udev_device_ids
                .iter()
                .any(|(known, _)| *known == node)
            {
                continue;
            }
            match open_and_integrate(state, node) {
                Ok(()) if state.drm_devices.contains(node) => continue,
                Ok(()) => {
                    queue_changed_device(&mut state.udev_changed_devices, node);
                    continue;
                }
                Err(error) => {
                    queue_changed_device(&mut state.udev_changed_devices, node);
                    state.error = Some(io::Error::other(format!(
                        "deferred DRM device integration for {node} failed: {error}"
                    )));
                    continue;
                }
            }
        }

        #[cfg(feature = "gles")]
        if !state.gles_backends.contains_key(&node) {
            // A transient EGL/GLES initialization failure must be recoverable.
            // Previously this branch only requeued the device, so every later
            // DRM event repeated the same check without ever rebuilding GBM
            // or retrying the renderer. Re-establish dependencies in order,
            // while keeping the existing DRM device owner intact.
            if !super::super::gbm_lifecycle::has_gbm_device(state, node)
                && let Err(error) = super::super::gbm_lifecycle::register_gbm_device(state, node)
            {
                tracing::warn!(%node, %error, "AureaOS: deferred GBM recovery is still unavailable");
                queue_changed_device(&mut state.udev_changed_devices, node);
                continue;
            }

            if !super::super::gles_lifecycle::initialize_gles_backend(state, node) {
                queue_changed_device(&mut state.udev_changed_devices, node);
                continue;
            }
            super::super::gles_lifecycle::refresh_gles_dmabuf_feedback(state);
        }

        let result = restore_before_publish(
            state,
            |state| initialize_drm_surfaces(state, node),
            |state| refresh_device_outputs(state, node),
        );
        if let Err(error) = result {
            queue_changed_device(&mut state.udev_changed_devices, node);
            state.error = Some(io::Error::other(format!(
                "deferred DRM output refresh for {node} failed: {error}"
            )));
        }
    }
}

/// Registers discovery metadata once, then integrates the opened device if the
/// seat is active. Open failures are non-fatal so unrelated GPUs keep running.
///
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
            // A Smithay presenter owns its swapchain lifecycle. VBlank is
            // consumed only by the Smithay presenter that owns its CRTC.
            match state.smithay_outputs.on_vblank(node, crtc) {
                Ok(Some(output_id)) => {
                    // The matching CRTC VBlank confirms that a queued frame
                    // reached scanout. Complete client callbacks only now, not
                    // when rendering or KMS queue submission merely succeeds.
                    state.compositor.complete_frame_callbacks(output_id);
                    if let Some(transaction) = state.pending_display_configuration.as_mut() {
                        transaction.on_vblank(output_id);
                    }
                    retry_invalidated_kms_batch(state);
                    super::super::display_configuration::complete_if_ready(state);
                    // Completing the last participant VBlank can release a
                    // deferred Udev refresh even when no invalidated KMS batch
                    // needed recovery. The retry helper itself verifies that
                    // the display transaction and staged batch are fully clear.
                    retry_queued_device_changes(state);
                    return;
                }
                Ok(None) if state.smithay_outputs.owns_crtc(node, crtc) => {
                    retry_invalidated_kms_batch(state);
                    retry_queued_device_changes(state);
                    return;
                }
                Ok(None) => {}
                Err(error) => {
                    // A failed VBlank completion leaves the submitted
                    // swapchain buffer owned until KMS has been explicitly
                    // quiesced. Clear this output first; only then can its
                    // pending-frame guard be released and the batch rolled back.
                    let output_disable = state
                        .smithay_outputs
                        .output_for_crtc(node, crtc)
                        .ok_or_else(|| format!("no Smithay presenter owns {node}, CRTC {crtc:?}"))
                        .and_then(|output_id| state.smithay_outputs.disable_output(output_id));
                    let rollback = state.smithay_outputs.abort_staged_mode_batch();
                    let message = match (output_disable, rollback) {
                        (Ok(()), Ok(())) => format!(
                            "Smithay GLES presentation completion failed for {node}, CRTC {crtc:?}: {error}; output was safely disabled"
                        ),
                        (Err(disable_error), Ok(())) => format!(
                            "Smithay GLES presentation completion failed for {node}, CRTC {crtc:?}: {error}; output disable failed: {disable_error}"
                        ),
                        (Ok(()), Err(rollback_error)) => format!(
                            "Smithay GLES presentation completion failed for {node}, CRTC {crtc:?}: {error}; KMS transaction rollback failed: {rollback_error}"
                        ),
                        (Err(disable_error), Err(rollback_error)) => format!(
                            "Smithay GLES presentation completion failed for {node}, CRTC {crtc:?}: {error}; output disable failed: {disable_error}; KMS transaction rollback failed: {rollback_error}"
                        ),
                    };
                    if let Some(transaction) = state.pending_display_configuration.take() {
                        transaction.complete(Err(message.clone()));
                    }
                    state.error = Some(io::Error::other(message));
                    return;
                }
            }
            // Even a VBlank unrelated to a queued frame is a safe event-loop
            // point: a previous rollback attempt may have failed transiently
            // and must not depend on another compositor frame being requested.
            retry_invalidated_kms_batch(state);
            retry_queued_device_changes(state);
        }
        smithay::backend::drm::DrmEvent::Error(error) => {
            // A DRM notifier error can prevent a staged participant from
            // ever delivering its VBlank. Quiesce every presenter on the
            // affected device before attempting rollback: a successful clear
            // releases any uncertain pending-frame ownership, while failures
            // retain the registry metadata and dependent graphics resources.
            let disable = state.smithay_outputs.disable_device(node.dev_id());
            let rollback = state.smithay_outputs.abort_staged_mode_batch();
            let message = match (disable, rollback) {
                (Ok(()), Ok(())) => {
                    format!("DRM device {node}: {error}; affected outputs were safely disabled")
                }
                (Err(disable_error), Ok(())) => format!(
                    "DRM device {node}: {error}; affected output disable failed: {disable_error}"
                ),
                (Ok(()), Err(rollback_error)) => format!(
                    "DRM device {node}: {error}; KMS transaction rollback failed: {rollback_error}"
                ),
                (Err(disable_error), Err(rollback_error)) => format!(
                    "DRM device {node}: {error}; affected output disable failed: {disable_error}; KMS transaction rollback failed: {rollback_error}"
                ),
            };
            if let Some(transaction) = state.pending_display_configuration.take() {
                transaction.complete(Err(message.clone()));
            }
            state.error = Some(io::Error::other(message));
        }
    }
}

/// Dispatches DRM events decoded by Aurea KMS without Smithay's notifier.
fn handle_native_kms_event(state: &mut WaylandState, node: DrmNode, event: KmsKernelEvent) {
    match event {
        KmsKernelEvent::PageFlip { crtc_id, .. } | KmsKernelEvent::Vblank { crtc_id, .. } => {
            let crtc = drm::control::crtc::Handle::from(crtc_id);
            handle_drm_event(state, node, smithay::backend::drm::DrmEvent::VBlank(crtc));
        }
        KmsKernelEvent::Unknown { payload } => {
            tracing::debug!(%node, payload_len = payload.len(), "AureaOS ignored an unrecognized DRM event");
        }
    }
}

/// Quiesces the affected device after the native DRM event stream fails.
fn handle_native_kms_error(state: &mut WaylandState, node: DrmNode, error: String) {
    let disable = state.smithay_outputs.disable_device(node.dev_id());
    let rollback = state.smithay_outputs.abort_staged_mode_batch();
    let message = match (disable, rollback) {
        (Ok(()), Ok(())) => format!("DRM device {node}: {error}; affected outputs were safely disabled"),
        (Err(disable_error), Ok(())) => format!("DRM device {node}: {error}; output disable failed: {disable_error}"),
        (Ok(()), Err(rollback_error)) => format!("DRM device {node}: {error}; KMS transaction rollback failed: {rollback_error}"),
        (Err(disable_error), Err(rollback_error)) => format!("DRM device {node}: {error}; output disable failed: {disable_error}; KMS transaction rollback failed: {rollback_error}"),
    };
    if let Some(transaction) = state.pending_display_configuration.take() {
        transaction.complete(Err(message.clone()));
    }
    state.error = Some(io::Error::other(message));
}

pub(super) fn add_device(state: &mut WaylandState, node: DrmNode, path: PathBuf) -> io::Result<()> {
    if !state
        .udev_device_ids
        .iter()
        .any(|(known, _)| *known == node)
    {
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

        track_device(&mut state.udev_device_ids, node, path);
        let _ = state.gpu_manager.select_primary_by_policy();
    }

    if state.session_active && !state.drm_devices.contains(node) {
        if state.pending_display_configuration.is_some()
            || !state.smithay_outputs.staged_mode_outputs().is_empty()
        {
            // Do not publish a newly discovered GPU's outputs while a detached
            // display candidate is awaiting VBlank; its eventual commit could
            // otherwise overwrite the newly integrated output inventory.
            queue_changed_device(&mut state.udev_changed_devices, node);
            return Ok(());
        }
        // Retain the discovery until integration is confirmed. A transient
        // open failure must not silently lose a hotplugged GPU: a later safe
        // DRM event or session activation can retry it.
        queue_changed_device(&mut state.udev_changed_devices, node);
        open_and_integrate(state, node)?;
        if state.drm_devices.contains(node) {
            forget_changed_device(&mut state.udev_changed_devices, node);
        }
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

    if let Err(error) = super::super::gbm_lifecycle::register_gbm_device(state, node) {
        eprintln!("AureaOS: GBM unavailable for newly opened DRM device {node}: {error}");
    }

    #[cfg(feature = "gles")]
    {
        super::super::gles_lifecycle::initialize_gles_backend(state, node);
        super::super::gles_lifecycle::refresh_gles_dmabuf_feedback(state);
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
            && let Err(clear_error) = super::super::drm_surface_lifecycle::clear_manager(surfaces)
        {
            return Err(io::Error::other(format!(
                "{error}; rollback could not disable KMS surfaces for {node}: {clear_error}; graphics dependencies remain retained"
            )));
        }

        state.drm_surfaces.remove(&node);
        remove_device_notifier(state, node);
        #[cfg(feature = "gles")]
        super::super::gles_lifecycle::remove_gles_backend(state, node);
        super::super::gbm_lifecycle::remove_gbm_device(state, node);
        close_managed_drm_device(state, node).map_err(io::Error::other)?;
        // Refresh after all resources for the failed integration have been
        // removed, so the active renderer set cannot include this device.
        #[cfg(feature = "gles")]
        super::super::gles_lifecycle::refresh_gles_dmabuf_feedback(state);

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

pub(super) fn initialize_drm_surfaces(state: &mut WaylandState, node: DrmNode) -> io::Result<()> {
    // Surface replacement tears down every presenter on this device. It must
    // never race a display transaction whose first post-modeset frames are
    // still waiting for their matching CRTC VBlanks. The normal Udev retry
    // path waits for the transaction owner to commit or roll back first; this
    // guard also protects activation and future callers that bypass that path.
    if state.pending_display_configuration.is_some()
        || !state.smithay_outputs.staged_mode_outputs().is_empty()
    {
        return Err(io::Error::other(format!(
            "cannot refresh DRM surfaces for {node} while a display configuration or KMS mode batch is still active"
        )));
    }
    if state
        .smithay_outputs
        .device_has_pending_frames(node.dev_id())
    {
        return Err(io::Error::other(format!(
            "cannot refresh DRM surfaces for {node} while a page flip still owns its submitted buffer"
        )));
    }

    // A refresh replaces every presenter on this DRM device, not only the
    // connectors that Udev later reports as changed. Invalidate the complete
    // device membership before tearing down any presenter so an in-flight
    // multi-output modeset can never commit using stale KMS ownership.
    let device_id = node.dev_id();
    if state
        .pending_display_configuration
        .as_ref()
        .is_some_and(|transaction| {
            transaction
                .changed_outputs()
                .iter()
                .any(|output_id| ((*output_id >> 32) as u64) == device_id)
        })
        && let Some(transaction) = state.pending_display_configuration.as_mut()
    {
        transaction.invalidate();
    }

    state
        .smithay_outputs
        .invalidate_batch_for_device(device_id)
        .map_err(|error| {
            io::Error::other(format!(
                "cannot refresh DRM surfaces for {node}; staged KMS transaction recovery is incomplete: {error}"
            ))
        })?;
    super::super::display_configuration::discard_invalidated_if_rolled_back(state);

    // First disable every Smithay-owned KMS plane while this DRM device is
    // still active. If any disable fails, retain every presenter and its
    // graphics dependencies rather than dropping buffers that may still scan out.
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
        super::super::drm_surface_lifecycle::clear_manager(existing).map_err(|error| {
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

pub(in crate::server) fn register_device_notifier(
    state: &mut WaylandState,
    node: DrmNode,
) -> io::Result<()> {
    if state.drm_notifiers.contains_key(&node) {
        return Ok(());
    }

    let handle = state
        .loop_handle
        .clone()
        .ok_or_else(|| io::Error::other("Calloop handle is unavailable"))?;

    // Both descriptors are duplicated from Aurea Session's authoritative
    // registration. The source polls readiness; the native device drains events.
    let native_device = state
        .drm_devices
        .get(node)
        .ok_or_else(|| io::Error::other(format!("DRM device {node} is not managed")))?
        .native_kms_device()
        .map_err(io::Error::other)?;
    let source = create_event_source(&native_device)?;

    let token = handle
        .insert_source(source, move |_, _, state| {
            match receive_kernel_events(&native_device) {
                Ok(events) => {
                    for event in events {
                        handle_native_kms_event(state, node, event);
                    }
                }
                Err(error) => handle_native_kms_error(state, node, error),
            }
        })
        .map_err(io::Error::other)?;

    state.drm_notifiers.insert(node, token);
    Ok(())
}

pub(super) fn remove_device_notifier(state: &mut WaylandState, node: DrmNode) {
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
        // Defer both new-device integration and existing-device refresh until
        // the active display transaction has completed all participant VBlanks
        // and published (or rolled back) its logical state. A newly published
        // output could otherwise be lost when the detached candidate commits.
        if state.pending_display_configuration.is_some()
            || !state.smithay_outputs.staged_mode_outputs().is_empty()
        {
            return Ok(());
        }

        if state.drm_devices.contains(node) {
            #[cfg(feature = "gles")]
            if !state.gles_backends.contains_key(&node) {
                return Err(io::Error::other(format!(
                    "cannot refresh DRM device {node}: Smithay GLES2/EGL renderer is unavailable"
                )));
            }
            let restore_result = restore_before_publish(
                state,
                |state| initialize_drm_surfaces(state, node),
                |state| refresh_device_outputs(state, node),
            );

            // Keep the existing output/presenter ownership intact on a
            // failed refresh. In particular, a failed Smithay KMS disable
            // must never be followed by dropping the presenter through
            // remove_device_outputs().
            restore_result?;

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
    // Invalidate any in-flight multi-output transaction before its presenters
    // are removed. Surviving outputs are rolled back now or after their VBlank.
    if let Some(transaction) = state.pending_display_configuration.as_mut() {
        let affected = transaction
            .changed_outputs()
            .iter()
            .any(|output_id| ((*output_id >> 32) as u64) == node.dev_id());
        if affected {
            transaction.invalidate();
        }
    }

    let recovery_error = state
        .smithay_outputs
        .invalidate_batch_for_device(node.dev_id())
        .err()
        .map(|error| {
            io::Error::other(format!(
                "KMS transaction recovery after removing {node} needs attention: {error}"
            ))
        });

    super::super::display_configuration::discard_invalidated_if_rolled_back(state);

    // Udev has already confirmed physical removal. A failed rollback on a
    // surviving GPU must be reported, but must never prevent cleanup of the
    // device that no longer exists.
    remove_device_outputs(state, node);

    // This path runs only after Udev has confirmed device removal. The
    // kernel has detached the DRM device and torn down its KMS state, so do
    // not issue further KMS ioctls against the unplugged device. Release
    // userspace scanout references first, then their GBM/GLES/DRM owners.
    remove_device_notifier(state, node);
    if let Some(surfaces) = state.drm_surfaces.get_mut(&node) {
        surfaces.release_after_device_removal();
    }
    state.drm_surfaces.remove(&node);

    // Release GBM resources before removing the DRM device they depend on.
    #[cfg(feature = "gles")]
    super::super::gles_lifecycle::remove_gles_backend(state, node);
    super::super::gbm_lifecycle::remove_gbm_device(state, node);

    let close_error = close_managed_drm_device(state, node).err();
    if let Some(identity) = DrmDeviceIdentity::from_device_number(node.dev_id()) {
        state.drm_device_registry.remove(identity);
    }

    forget_changed_device(&mut state.udev_changed_devices, node);

    if let Some(path) = forget_device(&mut state.udev_device_ids, node)
        && !state
            .udev_device_ids
            .iter()
            .any(|(_, remaining)| remaining == &path)
    {
        state.gpu_manager.remove_device(&path);
        state.gpu_manager.select_primary_by_policy();
    }

    // Recompute feedback only after the GPU policy has selected its new
    // primary device. Refreshing before this point can still resolve the
    // unplugged GPU as primary and leave the old feedback published.
    #[cfg(feature = "gles")]
    super::super::gles_lifecycle::refresh_gles_dmabuf_feedback(state);

    if recovery_error.is_some() || close_error.is_some() {
        let errors = [recovery_error.map(|error| error.to_string()), close_error]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        return Err(io::Error::other(errors.join("; ")));
    }

    Ok(())
}
