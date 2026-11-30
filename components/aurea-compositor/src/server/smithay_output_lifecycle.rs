// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Transactional construction of Smithay GLES presenters for published outputs.

use std::io;

use smithay::{backend::drm::DrmNode, utils::Size};

use crate::{
    drm::{output_registry::SmithayOutputRegistryError, smithay_output::SmithayDrmOutput},
    output::OutputId,
};

use super::state::WaylandState;

/// Creates the Smithay presenter for every published output owned by a DRM node.
///
/// Each surface is transferred independently. If Smithay consumes a surface
/// but cannot construct its compositor, the original KMS assignment is
/// recreated before returning the error. The DRM device, GBM device and
/// notifier remain owned by WaylandState throughout this operation.
pub(super) fn initialize_device_outputs(state: &mut WaylandState, node: DrmNode) -> io::Result<()> {
    let output_ids = state
        .drm_surfaces
        .get(&node)
        .map(|surfaces| surfaces.iter().map(|(id, _)| *id).collect::<Vec<_>>())
        .unwrap_or_default();

    for output_id in output_ids {
        if state.smithay_outputs.get(output_id).is_some() {
            continue;
        }

        let Some(output) = state.compositor.wayland_output(output_id) else {
            return Err(io::Error::other(format!(
                "AureaOS: cannot create Smithay presenter for {output_id}: its Wayland output is not published"
            )));
        };
        let Some(gbm) = state.gbm_devices.get(node).cloned() else {
            return Err(io::Error::other(format!(
                "AureaOS: cannot create Smithay presenter for {output_id}: GBM device {node} is unavailable"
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
            gbm,
            Size::from((64, 64)),
            gles,
        );

        let presenter = match presenter {
            Ok(presenter) => presenter,
            Err(error) => {
                restore_legacy_surface(state, node, output_id, connector, native_modes, recovery)?;
                return Err(io::Error::other(format!(
                    "AureaOS: Smithay presenter construction failed for {output_id}: {error}"
                )));
            }
        };

        if let Err(error) = state.smithay_outputs.insert(output_id, presenter) {
            restore_legacy_surface(state, node, output_id, connector, native_modes, recovery)?;
            return Err(io::Error::other(format!(
                "AureaOS: Smithay presenter registration failed for {output_id}: {error}"
            )));
        }
    }

    Ok(())
}

fn restore_legacy_surface(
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
    let device = state
        .drm_devices
        .get_mut(node)
        .ok_or_else(|| io::Error::other(format!(
            "DRM device {node} disappeared while restoring output {output_id}"
        )))?;
    let manager = state
        .drm_surfaces
        .get_mut(&node)
        .ok_or_else(|| io::Error::other(format!(
            "DRM surface manager {node} disappeared while restoring output {output_id}"
        )))?;
    manager
        .restore_after_failed_smithay_handoff(device, output_id, connector, native_modes, recovery)
        .map_err(io::Error::other)
}

#[allow(dead_code)]
fn _registry_error_is_reported(error: SmithayOutputRegistryError) -> String {
    error.to_string()
}
