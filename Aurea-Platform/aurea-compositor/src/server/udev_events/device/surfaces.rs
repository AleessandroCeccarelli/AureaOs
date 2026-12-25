// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM surface replacement with explicit KMS teardown ordering.

use std::io;

use smithay::backend::drm::DrmNode;

use super::super::super::state::WaylandState;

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
    super::super::super::display_configuration::discard_invalidated_if_rolled_back(state);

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

    if !super::super::super::gbm_lifecycle::output_presentation_ready(state.gbm_devices.contains(node)) {
        return Err(io::Error::other(format!(
            "DRM device {node} has no usable GBM presentation device"
        )));
    }

    // Never drop an existing manager until every KMS surface was disabled.
    if let Some(existing) = state.drm_surfaces.get_mut(&node) {
        super::super::super::drm_surface_lifecycle::clear_manager(existing).map_err(|error| {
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
