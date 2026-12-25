// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Calloop notifier registration and release for DRM kernel events.

use std::io;

use aurea_kms::{create_event_source, receive_kernel_events, DrmDeviceResource};
use smithay::backend::drm::DrmNode;

use super::super::super::state::WaylandState;
use super::events::{handle_native_kms_error, handle_native_kms_event};
use super::super::tracking::take_notifier_token;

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

    let resource_result = state
        .drm_devices
        .get_mut(node)
        .ok_or_else(|| io::Error::other(format!("DRM device {node} disappeared during notifier registration")))?
        .acquire_resource(DrmDeviceResource::EventNotifier);
    if let Err(error) = resource_result {
        handle.remove(token);
        return Err(io::Error::other(error));
    }

    state.drm_notifiers.insert(node, token);
    Ok(())
}

pub(super) fn remove_device_notifier(state: &mut WaylandState, node: DrmNode) {
    if let Some(token) = take_notifier_token(&mut state.drm_notifiers, &node) {
        if let Some(handle) = state.loop_handle.as_ref() {
            handle.remove(token);
        }
        if let Some(device) = state.drm_devices.get_mut(node)
            && let Err(error) = device.release_resource(DrmDeviceResource::EventNotifier)
        {
            state.error = Some(io::Error::other(format!(
                "AureaOS could not release the DRM event-notifier lease for {node}: {error}"
            )));
        }
    }
}
