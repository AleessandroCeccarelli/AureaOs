// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Deferred device and KMS recovery at safe event-loop points.

use std::io;

use smithay::backend::drm::DrmNode;

use super::super::super::state::WaylandState;
use super::lifecycle::open_and_integrate;
use super::surfaces::initialize_drm_surfaces;
use super::super::outputs::{refresh_device_outputs, restore_before_publish};

/// Retries invalidated KMS recovery whenever a DRM notifier provides a safe point.
pub(super) fn retry_invalidated_kms_batch(state: &mut WaylandState) -> bool {
    match state.smithay_outputs.retry_invalidated_mode_batch() {
        Ok(true) => {
            super::super::super::display_configuration::discard_invalidated_if_rolled_back(state);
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
pub(super) fn retry_queued_device_changes(state: &mut WaylandState) {
    if !state.session_active
        || state.pending_display_configuration.is_some()
        || !state.smithay_outputs.staged_mode_outputs().is_empty()
    {
        return;
    }

    let pending = state.udev_inventory.take_changes();
    for node in pending {
        if !state.drm_devices.contains(node) {
            // A newly discovered GPU has no GLES renderer yet. Integrate it
            // first so open_and_integrate can establish GBM and EGL/GLES;
            // checking renderer readiness before this branch would keep every
            // deferred new device in the queue forever.
            if !state.udev_inventory.contains(node)
            {
                continue;
            }
            match open_and_integrate(state, node) {
                Ok(()) if state.drm_devices.contains(node) => continue,
                Ok(()) => {
                    state.udev_inventory.queue_change(node);
                    continue;
                }
                Err(error) => {
                    state.udev_inventory.queue_change(node);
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
            if !super::super::super::gbm_lifecycle::has_gbm_device(state, node)
                && let Err(error) = super::super::super::gbm_lifecycle::register_gbm_device(state, node)
            {
                tracing::warn!(%node, %error, "AureaOS: deferred GBM recovery is still unavailable");
                state.udev_inventory.queue_change(node);
                continue;
            }

            if !super::super::super::gles_lifecycle::initialize_gles_backend(state, node) {
                state.udev_inventory.queue_change(node);
                continue;
            }
            super::super::super::gles_lifecycle::refresh_gles_dmabuf_feedback(state);
        }

        let result = restore_before_publish(
            state,
            |state| initialize_drm_surfaces(state, node),
            |state| refresh_device_outputs(state, node),
        );
        if let Err(error) = result {
            state.udev_inventory.queue_change(node);
            state.error = Some(io::Error::other(format!(
                "deferred DRM output refresh for {node} failed: {error}"
            )));
        }
    }
}
