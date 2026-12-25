// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Udev change reconciliation and physical-device removal.

use std::io;

use aurea_drm::DrmDeviceIdentity;
use smithay::backend::drm::DrmNode;

use super::super::super::state::WaylandState;
use super::lifecycle::close_managed_drm_device;
use super::notifier::remove_device_notifier;
use super::surfaces::initialize_drm_surfaces;
use super::super::outputs::{refresh_device_outputs, remove_device_outputs, restore_before_publish};

pub(super) fn changed_device(state: &mut WaylandState, node: DrmNode) -> io::Result<()> {
    if !state.udev_inventory.contains(node) {
        return Ok(());
    }

    state.udev_inventory.queue_change(node);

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

            state.udev_inventory.forget_change(node);
        } else {
            open_and_integrate(state, node)?;

            if state.drm_devices.contains(node) {
                state.udev_inventory.forget_change(node);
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

    super::super::super::display_configuration::discard_invalidated_if_rolled_back(state);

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
    super::super::super::gles_lifecycle::remove_gles_backend(state, node);
    super::super::super::gbm_lifecycle::remove_gbm_device(state, node);

    let close_error = close_managed_drm_device(state, node).err();
    if let Some(identity) = DrmDeviceIdentity::from_device_number(node.dev_id()) {
        state.drm_device_registry.remove(identity);
    }

    state.udev_inventory.forget_change(node);

    if let Some(path) = state.udev_inventory.remove(node)
        && !state
            .udev_inventory
            .entries()
            .any(|(_, remaining)| remaining == path.as_path())
    {
        state.gpu_manager.remove_device(&path);
        state.gpu_manager.select_primary_by_policy();
    }

    // Recompute feedback only after the GPU policy has selected its new
    // primary device. Refreshing before this point can still resolve the
    // unplugged GPU as primary and leave the old feedback published.
    #[cfg(feature = "gles")]
    super::super::super::gles_lifecycle::refresh_gles_dmabuf_feedback(state);

    if recovery_error.is_some() || close_error.is_some() {
        let errors = [recovery_error.map(|error| error.to_string()), close_error]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        return Err(io::Error::other(errors.join("; ")));
    }

    Ok(())
}
