// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Transactional construction of Smithay GLES presenters for published outputs.

use std::{collections::HashSet, io};

use smithay::{backend::drm::DrmNode, utils::Size};

use crate::{drm::smithay_output::SmithayDrmOutput, output::OutputId};

use super::state::WaylandState;

/// Verifies the complete device handoff before transferring its first KMS surface.
///
/// This catches missing Wayland outputs, renderer state, stale surface ownership,
/// and CRTC collisions without leaving a partially initialized presenter set.
fn preflight_device_outputs(state: &mut WaylandState, node: DrmNode) -> io::Result<Vec<OutputId>> {
    let Some(surfaces) = state.drm_surfaces.get(&node) else {
        return Ok(Vec::new());
    };
    if !state.gles_backends.contains_key(&node) {
        return Err(io::Error::other(format!(
            "AureaOS: GLES2/EGL renderer {node} is unavailable before Smithay output handoff"
        )));
    }

    let mut output_ids = Vec::with_capacity(surfaces.iter().count());
    let mut crtcs = HashSet::new();
    for (output_id, managed) in surfaces.iter() {
        if state.smithay_outputs.get(*output_id).is_some() {
            continue;
        }
        if state
            .compositor
            .output_manager()
            .registry()
            .get(*output_id)
            .is_none()
        {
            return Err(io::Error::other(format!(
                "AureaOS: cannot create Smithay presenter for {output_id}: logical output is not registered"
            )));
        }
        if state.compositor.wayland_output(*output_id).is_none() {
            return Err(io::Error::other(format!(
                "AureaOS: cannot create Smithay presenter for {output_id}: its Wayland output is not published"
            )));
        }
        if state
            .smithay_outputs
            .owns_crtc(node.clone(), managed.crtc())
        {
            return Err(io::Error::other(format!(
                "AureaOS: CRTC {:?} for output {output_id} is already owned by a Smithay presenter",
                managed.crtc()
            )));
        }
        if !crtcs.insert(managed.crtc()) {
            return Err(io::Error::other(format!(
                "AureaOS: DRM surface manager assigned CRTC {:?} more than once",
                managed.crtc()
            )));
        }
        if managed.native_modes().is_empty() {
            return Err(io::Error::other(format!(
                "AureaOS: output {output_id} has no native DRM mode catalogue"
            )));
        }
        output_ids.push(*output_id);
    }
    Ok(output_ids)
}

/// Creates the Smithay presenter for every published output owned by a DRM node.
///
/// Each surface is transferred independently. A complete preflight is performed
/// before the first handoff; if Smithay consumes a surface but cannot construct
/// its compositor, the original KMS assignment is recreated before returning.
/// The DRM device, GBM device and notifier remain owned by WaylandState.
pub(super) fn initialize_device_outputs(state: &mut WaylandState, node: DrmNode) -> io::Result<()> {
    let output_ids = preflight_device_outputs(state, node)?;

    for output_id in output_ids {
        if state.smithay_outputs.get(output_id).is_some() {
            continue;
        }

        let Some(output) = state.compositor.wayland_output(output_id) else {
            return Err(io::Error::other(format!(
                "AureaOS: cannot create Smithay presenter for {output_id}: its Wayland output is not published"
            )));
        };
        let Some(gles) = state.gles_backends.get(&node) else {
            return Err(io::Error::other(format!(
                "AureaOS: cannot create Smithay presenter for {output_id}: GLES2/EGL renderer {node} is unavailable"
            )));
        };

        let transfer = state
            .drm_surfaces
            .get_mut(&node)
            .ok_or_else(|| io::Error::other(format!("DRM surface manager {node} disappeared")))?
            .take_for_smithay(output_id)
            .map_err(io::Error::other)?;

        let recovery = transfer.recovery;
        let connector = transfer.connector;
        let native_modes = transfer.native_modes;
        let presenter = SmithayDrmOutput::new(
            &output,
            transfer.surface,
            node,
            Size::from((64, 64)),
            gles,
            native_modes.clone(),
        );

        let presenter = match presenter {
            Ok(presenter) => presenter,
            Err(error) => {
                restore_unhanded_surface(
                    state,
                    node,
                    output_id,
                    connector,
                    native_modes,
                    recovery,
                )?;
                return Err(io::Error::other(format!(
                    "AureaOS: Smithay presenter construction failed for {output_id}: {error}"
                )));
            }
        };

        if let Err(error) = state.smithay_outputs.insert(output_id, presenter) {
            restore_unhanded_surface(state, node, output_id, connector, native_modes, recovery)?;
            return Err(io::Error::other(format!(
                "AureaOS: Smithay presenter registration failed for {output_id}: {error}"
            )));
        }
    }

    Ok(())
}

fn restore_unhanded_surface(
    state: &mut WaylandState,
    node: DrmNode,
    output_id: OutputId,
    connector: smithay::reexports::drm::control::connector::Handle,
    native_modes: Vec<(
        crate::drm::output::DrmModeInfo,
        smithay::reexports::drm::control::Mode,
    )>,
    recovery: crate::drm::surfaces::DrmSurfaceRecovery,
) -> io::Result<()> {
    let device = state.drm_devices.get_mut(node).ok_or_else(|| {
        io::Error::other(format!(
            "DRM device {node} disappeared while restoring output {output_id}"
        ))
    })?;
    let manager = state.drm_surfaces.get_mut(&node).ok_or_else(|| {
        io::Error::other(format!(
            "DRM surface manager {node} disappeared while restoring output {output_id}"
        ))
    })?;
    manager
        .restore_after_failed_smithay_handoff(device, output_id, connector, native_modes, recovery)
        .map_err(io::Error::other)
}
