// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Logical output publication and KMS-before-Wayland restoration ordering.

use std::io;

use smithay::backend::drm::DrmNode;

use crate::{drm::outputs::reconcile_drm_outputs_with_identity, output::OutputId};

use super::super::state::WaylandState;

/// Restores native scanout surfaces before publishing their logical outputs.
///
/// Keeping this order in one helper prevents hotplug/session recovery from
/// advertising outputs before a working KMS path exists.
pub(in crate::server) fn restore_before_publish<C, E>(
    state: &mut C,
    restore_surfaces: impl FnOnce(&mut C) -> Result<(), E>,
    publish_outputs: impl FnOnce(&mut C) -> Result<(), E>,
) -> Result<(), E> {
    restore_surfaces(state)?;
    publish_outputs(state)
}

pub(in crate::server) fn output_ids_for_device(
    state: &mut WaylandState,
    node: DrmNode,
) -> Vec<OutputId> {
    let device_id = node.dev_id() as u64;

    state
        .compositor
        .output_manager()
        .registry()
        .iter()
        .filter(|output| output_belongs_to_device(output.id(), device_id))
        .map(|output| output.id())
        .collect()
}

pub(in crate::server) fn remove_device_outputs(state: &mut WaylandState, node: DrmNode) {
    // Callers reach this point only after successful device-wide KMS disable
    // or confirmed physical removal. Both are safe completion boundaries.
    state
        .compositor
        .complete_dmabuf_device_frames(node.dev_id() as u64);
    let ids = output_ids_for_device(state, node);

    for id in ids {
        if let Some(transaction) = state.pending_display_configuration.as_mut() {
            transaction.invalidate_output(id);
        }
        if let Err(error) = state.smithay_outputs.invalidate_batch_for_output(id) {
            state.error = Some(io::Error::other(format!(
                "KMS transaction recovery while removing output {id}: {error}"
            )));
        }
        state.smithay_outputs.remove(id);
        state.drm_display_identities.remove(id);
        state.compositor.unpublish_wayland_output(id);
        state.compositor.forget_output_frame_state(id);
        state.compositor.output_manager().unregister(id);
    }

    // Keep the public inventory synchronized with the authoritative output
    // registry after the complete device removal.
    if let Err(error) = state
        .display_inventory
        .reconcile_manager(state.compositor.output_manager())
    {
        state.error = Some(io::Error::other(error));
    }

    // A whole DRM device may disappear while the pointer is on one of its
    // outputs. Reposition it only after every output from that device is gone.
    state.compositor.center_pointer_on_primary_output();
}

pub(in crate::server) fn refresh_device_outputs(
    state: &mut WaylandState,
    node: DrmNode,
) -> io::Result<()> {
    let owned_ids = output_ids_for_device(state, node);
    let before = state.compositor.output_manager().clone();

    let (changes, identity_evidence) = {
        let Some(device) = state.drm_devices.get(node) else {
            return Ok(());
        };

        reconcile_drm_outputs_with_identity(device, state.compositor.output_manager(), &owned_ids)
            .map_err(io::Error::other)?
    };

    // Reconciliation has already identified connectors that disappeared.
    // Invalidate any transaction before touching their presenters; surviving
    // outputs must roll back rather than commit a partial set.
    for output_id in &changes.removed {
        if let Some(transaction) = state.pending_display_configuration.as_mut() {
            transaction.invalidate_output(*output_id);
        }
        if let Err(error) = state
            .smithay_outputs
            .invalidate_batch_for_output(*output_id)
        {
            state.error = Some(io::Error::other(format!(
                "KMS transaction recovery while reconciling removed output {output_id}: {error}"
            )));
        }
    }

    // A connector disappearing is not the same as its whole DRM device being
    // removed. Quiesce every surviving presenter before dropping its GBM/KMS
    // ownership. If any clear fails, restore the logical manager and retain all
    // presenters so scanout can never outlive its resources.
    for output_id in &changes.removed {
        if state.smithay_outputs.get(*output_id).is_some() {
            if let Err(error) = state.smithay_outputs.disable_output(*output_id) {
                *state.compositor.output_manager() = before.clone();
                state.compositor.request_all_output_frames();
                return Err(io::Error::other(format!(
                    "cannot remove DRM output {output_id}; Smithay KMS disable failed and the logical output set was restored: {error}"
                )));
            }
        }
    }

    for output_id in &changes.removed {
        state.compositor.complete_dmabuf_frame(*output_id);
        state.smithay_outputs.remove(*output_id);
        state.drm_display_identities.remove(*output_id);
    }

    state
        .drm_display_identities
        .replace_device(node.dev_id() as u64, identity_evidence);

    let display = state.display.handle();

    state
        .compositor
        .publish_output_reconciliation(&display, before, &changes)
        .map_err(io::Error::other)?;

    // The logical Wayland outputs must exist before Smithay presenters can
    // bind their output handles. Keep the public DisplayInventory behind the
    // stronger readiness boundary: reconcile it only after every presenter
    // for this device has been constructed and registered successfully.
    super::super::smithay_output_lifecycle::initialize_device_outputs(state, node)?;

    state
        .display_inventory
        .reconcile_manager(state.compositor.output_manager())
        .map_err(io::Error::other)?;

    state.compositor.center_pointer_on_primary_output();
    // Like Smithay Anvil, schedule an initial frame only after the hotplugged
    // output has a logical Wayland global and a native GLES/KMS presenter.
    state.compositor.request_all_output_frames();
    Ok(())
}

pub(in crate::server) fn output_belongs_to_device(output_id: OutputId, device_id: u64) -> bool {
    (output_id >> 32) as u64 == device_id
}
