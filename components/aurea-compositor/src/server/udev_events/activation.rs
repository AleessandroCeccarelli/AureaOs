// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Restores already discovered DRM devices when the compositor session resumes.

use std::collections::HashSet;

use super::{
    super::state::WaylandState,
    device::{initialize_drm_surfaces, open_and_integrate},
    outputs::{refresh_device_outputs, remove_device_outputs, restore_before_publish},
    tracking::{forget_changed_device, queue_changed_device, retry_pending_changes},
};

/// Restores graphics backends for existing devices, integrates devices
/// discovered while libseat was inactive and processes deferred output changes.
pub(in crate::server) fn activate_discovered_devices(state: &mut WaylandState) {
    if !state.session_active {
        return;
    }

    // Initialize GBM for devices already open in this active session. A clean
    // pause closes its DRM file contexts, so the common resume path reopens
    // discovered devices in the integration loop below.
    super::super::gbm_lifecycle::initialize_gbm_devices(state);

    // Recreate renderer contexts only after the session and GBM devices
    // are active again. GLES owns a clone of each GBM device plus EGL state,
    // so the pause path must drop it before GBM teardown and this path must
    // construct a fresh renderer before any Smithay presenter is rebuilt.
    let existing_nodes = state
        .drm_devices
        .iter()
        .map(|(node, _)| *node)
        .collect::<Vec<_>>();

    let mut restored_nodes = HashSet::new();
    // Keep devices whose resume failed in the normal deferred-recovery queue.
    // Do this after the current activation pass so we do not immediately retry
    // the same failing GPU twice in one event-loop callback.
    let mut retry_after_activation = Vec::new();

    for node in existing_nodes {
        #[cfg(feature = "gles")]
        if !super::super::gles_lifecycle::initialize_gles_backend(state, node) {
            eprintln!(
                "AureaOS: cannot restore KMS outputs for {node}: GLES2/EGL renderer is unavailable"
            );
            // Do not tear down/recreate native KMS surfaces when the renderer
            // could not be restored. Withdraw outputs only after retained
            // presenters have been safely disabled.
            withdraw_outputs_after_disable(state, node);
            retry_after_activation.push(node);
            continue;
        }
        let restore_result = restore_before_publish(
            state,
            |state| initialize_drm_surfaces(state, node),
            |state| refresh_device_outputs(state, node),
        );
        match restore_result {
            Ok(()) => {
                // refresh_device_outputs also reconstructs the Smithay GLES
                // presenters after publishing/reconciling the native outputs.
                restored_nodes.insert(node);
            }
            Err(error) => {
                eprintln!("AureaOS: unable to restore KMS/GLES outputs for {node}: {error}");
                // Withdraw globals only after every retained Smithay plane
                // has been disabled. A failed disable keeps presenters and
                // their GBM/GLES/DRM dependencies alive.
                withdraw_outputs_after_disable(state, node);
                retry_after_activation.push(node);
            }
        }
    }

    #[cfg(feature = "gles")]
    super::super::gles_lifecycle::refresh_gles_dmabuf_feedback(state);

    // Integrate devices discovered while the session was inactive.
    let discovered = state
        .udev_device_ids
        .iter()
        .map(|(node, _)| *node)
        .collect::<Vec<_>>();

    for node in discovered {
        if !state.drm_devices.contains(node) {
            // Devices discovered while the seat was inactive were not queued
            // by add_device(). Queue them before attempting integration so a
            // transient open/GBM/GLES failure survives this activation pass.
            queue_changed_device(&mut state.udev_changed_devices, node);
            match open_and_integrate(state, node) {
                Ok(()) if state.drm_devices.contains(node) => {
                    // open_and_integrate already restores KMS and publishes
                    // outputs, so no deferred connector refresh is needed.
                    forget_changed_device(&mut state.udev_changed_devices, node);
                }
                Ok(()) => {}
                Err(error) => {
                    eprintln!(
                        "AureaOS: deferred DRM device integration failed for {node}: {error}"
                    );
                }
            }
        }
    }

    // Retry connector changes that arrived while the session was inactive.
    let managed = state.drm_devices.iter().map(|(node, _)| *node).collect();

    let pending = std::mem::take(&mut state.udev_changed_devices);

    let (pending, failures) = retry_pending_changes(pending, &managed, |node| {
        if restored_nodes.contains(&node) {
            // Existing devices were already restored above; only reconcile
            // their logical outputs now.
            refresh_device_outputs(state, node)
        } else {
            // A device whose initial restore failed must establish KMS before
            // its refreshed logical outputs can be published.
            restore_before_publish(
                state,
                |state| initialize_drm_surfaces(state, node),
                |state| refresh_device_outputs(state, node),
            )
        }
    });

    state.udev_changed_devices = pending;
    for node in retry_after_activation {
        queue_changed_device(&mut state.udev_changed_devices, node);
    }

    for (node, error) in failures {
        // A failed KMS restore or output reconciliation must not leave stale
        // Wayland globals visible to clients, but scanout ownership takes
        // precedence: never drop a presenter whose plane could still be active.
        withdraw_outputs_after_disable(state, node);
        eprintln!("AureaOS: deferred DRM output refresh failed for {node}: {error}");
    }
}

/// Withdraws logical outputs only after Smithay has stopped every plane on
/// the device. On failure, retain the presenter registry and graphics owners.
fn withdraw_outputs_after_disable(state: &mut WaylandState, node: smithay::backend::drm::DrmNode) {
    match state.smithay_outputs.disable_device(node.dev_id() as u64) {
        Ok(()) => remove_device_outputs(state, node),
        Err(error) => eprintln!(
            "AureaOS: retaining outputs and Smithay presenters for {node}; KMS disable failed: {error}"
        ),
    }
}
