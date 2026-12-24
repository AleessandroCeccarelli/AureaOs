// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native DRM/KMS output initialization and validation.

use std::io;

use crate::{drm::surfaces::DrmSurfaceManager, server::state::WaylandState};

/// Initializes KMS surfaces and their matching logical Wayland outputs.
pub(super) fn initialize_outputs(state: &mut WaylandState) -> io::Result<()> {
    let nodes = state
        .drm_devices
        .iter()
        .map(|(node, _)| *node)
        .collect::<Vec<_>>();

    for node in nodes {
        if !super::gbm_lifecycle::output_presentation_ready(super::gbm_lifecycle::has_gbm_device(state, node)) {
            tracing::warn!(%node, "AureaOS: skipping outputs; the device-owned GBM allocator is unavailable");
            continue;
        }

        // Do not allocate native KMS surfaces for a device that cannot also
        // render them. The only supported presenter is Smithay GLES2/EGL;
        // deferring this check until presenter construction leaves a misleading
        // partially initialized output inventory behind.
        if !state.gles_backends.contains_key(&node) {
            tracing::error!(
                %node,
                "AureaOS: skipping outputs; the device has GBM but no initialized GLES2/EGL renderer"
            );
            continue;
        }

        tracing::info!(%node, "AureaOS: initializing native KMS output surfaces");
        let manager = {
            let Some(device) = state.drm_devices.get_mut(node) else {
                continue;
            };

            match DrmSurfaceManager::initialize(device) {
                Ok(manager) => manager,
                Err(failure) => {
                    let (partial_manager, cause) = failure.into_parts();
                    eprintln!("AureaOS: KMS surfaces unavailable for DRM device {node}: {cause}");
                    // Retain partially initialized surfaces for safe teardown.
                    state.drm_surfaces.insert(node, partial_manager);
                    continue;
                }
            }
        };

        let output_result = {
            let Some(device) = state.drm_devices.get(node) else {
                continue;
            };
            crate::drm::outputs::initialize_drm_outputs_with_identity(
                device,
                state.compositor.output_manager(),
            )
        };

        match output_result {
            Ok((0, identities)) => {
                state
                    .drm_display_identities
                    .replace_device(node.dev_id(), identities);
                tracing::warn!(%node, "AureaOS: no connected, usable display connectors were found");
                state.drm_surfaces.insert(node, manager);
            }
            Ok((_, identities)) => {
                state
                    .drm_display_identities
                    .replace_device(node.dev_id(), identities);
                state.drm_surfaces.insert(node, manager);
            }
            Err(error) => {
                tracing::error!(%node, %error, "AureaOS: logical output registration failed");
                // Keep native surface ownership even when logical registration fails.
                state.drm_surfaces.insert(node, manager);
            }
        }
    }

    validate_active_outputs(state)
}

/// Rejects logical outputs that cannot be presented by a retained KMS surface.
fn validate_active_outputs(state: &mut WaylandState) -> io::Result<()> {
    if state.drm_session.is_none() || !state.session_active {
        return Ok(());
    }

    let output_manager = state.compositor.output_manager();
    if output_manager.active_output_count() == 0 {
        let devices = state
            .drm_devices
            .iter()
            .map(|(node, _)| {
                let gbm = super::gbm_lifecycle::has_gbm_device(state, *node);
                let gles = state.gles_backends.contains_key(node);
                format!("{node} (GBM={}, GLES2/EGL={})", gbm, gles)
            })
            .collect::<Vec<_>>()
            .join(", ");
        return Err(io::Error::other(format!(
            "No usable display output was initialized. DRM presentation readiness: [{}]. Check the connected connector, compatible CRTC, GBM allocator, GLES2/EGL initialization and kernel modesetting.",
            if devices.is_empty() {
                "no DRM devices discovered".to_owned()
            } else {
                devices
            }
        )));
    }

    let unbacked_outputs = output_manager
        .registry()
        .iter()
        .filter(|output| output.is_enabled())
        .filter(|output| {
            !state
                .drm_surfaces
                .values()
                .any(|surfaces| surfaces.get(output.id()).is_some())
        })
        .map(|output| output.id())
        .collect::<Vec<_>>();

    if unbacked_outputs.is_empty() {
        return Ok(());
    }

    Err(io::Error::other(format!(
        "Enabled Wayland outputs have no native DRM/KMS surface: {}",
        unbacked_outputs
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    )))
}
