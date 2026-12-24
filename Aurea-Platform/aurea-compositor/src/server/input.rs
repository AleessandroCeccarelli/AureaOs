// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! libinput backend registration and touchpad configuration lifecycle.

use std::io;

use aurea_desktop_api::input::InputDeviceProvider;
use calloop::LoopHandle;

use crate::{drm::session::DrmSession, input::pointing};

mod native_dispatch;

use super::state::WaylandState;

/// Converts libinput microsecond timestamps to wrapping Wayland millisecond timestamps.
pub(super) fn wayland_time(microseconds: u64) -> u32 {
    (microseconds / 1_000) as u32
}

/// Reapplies saved touchpad profiles after a libseat session becomes active.
///
/// The input backend can retain device handles across VT switches while the
/// underlying kernel devices and libinput configuration may have been reset.
/// Invalidate the cache first, then configure every retained touchpad handle.
pub(super) fn reapply_touchpad_settings(state: &mut WaylandState) {
    let devices = state
        .linux_input_devices
        .device_ids()
        .into_iter()
        .filter(|id| {
            state
                .compositor
                .pointing_devices()
                .device(*id)
                .is_some_and(|descriptor| {
                    descriptor.kind == aurea_desktop_api::input::InputDeviceKind::Touchpad
                })
        })
        .collect::<Vec<_>>();

    for id in devices {
        // Remove only this device's cached profile before restoring it.
        state.applied_touchpad_settings.remove(id);
        let settings = state.compositor.touchpad_settings_for(id);
        let Some(report) = state.linux_input_devices.configure_touchpad(id, settings) else {
            tracing::warn!(
                device_id = id.0,
                "Touchpad could not be reconfigured after session activation"
            );
            continue;
        };

        state.compositor.record_touchpad_configuration(id, report);
        if !report.has_failures() {
            state.applied_touchpad_settings.mark_applied(id, settings);
        }
        tracing::info!(
            device_id = id.0,
            ?report,
            "Restored touchpad preferences after session activation"
        );
    }
}

/// Drains shell requests and applies them to retained live libinput devices.
pub(super) fn apply_pending_touchpad_settings(state: &mut WaylandState) {
    while let Ok(command) = state.touchpad_settings_receiver.try_recv() {
        let Some(descriptor) = state.compositor.pointing_devices().device(command.device) else {
            tracing::debug!(
                device_id = command.device.0,
                "Ignoring touchpad settings for an unknown device"
            );
            continue;
        };
        if descriptor.kind != aurea_desktop_api::input::InputDeviceKind::Touchpad {
            tracing::debug!(
                device_id = command.device.0,
                "Ignoring touchpad settings for a non-touchpad device"
            );
            continue;
        }
        if !state
            .compositor
            .set_touchpad_device_settings(command.device, command.settings)
        {
            tracing::warn!(
                device_id = command.device.0,
                "Touchpad settings profile was rejected"
            );
            continue;
        }

        if !state.linux_input_devices.contains(command.device) {
            tracing::warn!(
                device_id = command.device.0,
                "Touchpad has no live libinput handle"
            );
            continue;
        };
        let Some(report) = state
            .linux_input_devices
            .configure_touchpad(command.device, command.settings)
        else {
            tracing::warn!(
                device_id = command.device.0,
                "Live touchpad configuration is unavailable"
            );
            continue;
        };

        state
            .compositor
            .record_touchpad_configuration(command.device, report);
        if !report.has_failures() {
            state
                .applied_touchpad_settings
                .mark_applied(command.device, command.settings);
        }
        tracing::info!(
            device_id = command.device.0,
            ?report,
            "Applied live touchpad settings request"
        );
    }
    // Settings can also be changed by compositor-owned controls (without a
    // Shell command). Reconcile retained libinput handles against the current
    // per-device profile so those changes take effect on the physical device.
    let device_ids = state
        .linux_input_devices
        .device_ids()
        .into_iter()
        .filter(|id| {
            state
                .compositor
                .pointing_devices()
                .device(*id)
                .is_some_and(|d| d.kind == aurea_desktop_api::input::InputDeviceKind::Touchpad)
        })
        .collect::<Vec<_>>();
    for id in device_ids {
        let settings = state.compositor.touchpad_settings_for(id);
        if !state.applied_touchpad_settings.needs_apply(id, settings) {
            continue;
        }
        let Some(report) = state.linux_input_devices.configure_touchpad(id, settings) else {
            tracing::warn!(
                device_id = id.0,
                "Live touchpad configuration is unavailable"
            );
            continue;
        };
        state.compositor.record_touchpad_configuration(id, report);
        if !report.has_failures() {
            state.applied_touchpad_settings.mark_applied(id, settings);
        }
        tracing::info!(
            device_id = id.0,
            ?report,
            "Reconciled touchpad preferences with libinput"
        );
    }
}

/// Applies Shell touchpad gesture profiles to the compositor's device-scoped store.
#[cfg(feature = "drm")]
pub(super) fn apply_pending_touchpad_gesture_profiles(state: &mut WaylandState) {
    while let Ok(command) = state.touchpad_gesture_profiles_receiver.try_recv() {
        let Some(descriptor) = state.compositor.pointing_devices().device(command.device) else {
            tracing::debug!(
                device_id = command.device.0,
                "Ignoring gesture profile for an unknown device"
            );
            continue;
        };
        if descriptor.kind != aurea_desktop_api::input::InputDeviceKind::Touchpad {
            tracing::debug!(
                device_id = command.device.0,
                "Ignoring touchpad gesture profile for a non-touchpad device"
            );
            continue;
        }
        if !state
            .compositor
            .set_touchpad_gesture_profile(command.device, command.profile)
        {
            tracing::warn!(
                device_id = command.device.0,
                "Touchpad gesture profile was rejected"
            );
            continue;
        }
        tracing::info!(
            device_id = command.device.0,
            "Applied live touchpad gesture profile"
        );
    }
}

/// Applies Shell touchscreen operations to the compositor's device-scoped services.
#[cfg(feature = "drm")]
pub(super) fn apply_pending_touchscreen_commands(state: &mut WaylandState) {
    while let Ok(command) = state.touchscreen_receiver.try_recv() {
        use aurea_desktop_api::input::{InputDeviceKind, TouchscreenCommand};
        match command {
            TouchscreenCommand::SetCalibration {
                device,
                coefficients,
            } => {
                if !state
                    .compositor
                    .pointing_devices()
                    .device(device)
                    .is_some_and(|d| d.kind == InputDeviceKind::Touchscreen)
                {
                    tracing::debug!(
                        device_id = device.0,
                        "Ignoring calibration for a non-touchscreen or disconnected device"
                    );
                    continue;
                }
                if let Err(error) = state
                    .compositor
                    .set_touchscreen_calibration(device, coefficients)
                {
                    tracing::warn!(
                        device_id = device.0,
                        ?error,
                        "Touchscreen calibration request was rejected"
                    );
                } else {
                    tracing::info!(device_id = device.0, "Applied touchscreen calibration");
                }
            }

            TouchscreenCommand::BeginGuidedCalibration { device } => {
                if let Err(error) = state.compositor.begin_touchscreen_calibration(device) {
                    tracing::warn!(
                        device_id = device.0,
                        ?error,
                        "Guided touchscreen calibration could not start"
                    );
                } else {
                    tracing::info!(
                        device_id = device.0,
                        "Guided touchscreen calibration started"
                    );
                }
            }
            TouchscreenCommand::ConfirmGuidedCalibration { device } => {
                if let Err(error) = state.compositor.confirm_touchscreen_calibration(device) {
                    tracing::warn!(
                        device_id = device.0,
                        ?error,
                        "Guided touchscreen calibration confirmation failed"
                    );
                } else {
                    tracing::info!(device_id = device.0, "Guided touchscreen calibration saved");
                }
            }
            TouchscreenCommand::CancelGuidedCalibration { device } => {
                if state.compositor.cancel_touchscreen_calibration(device) {
                    tracing::info!(
                        device_id = device.0,
                        "Guided touchscreen calibration cancelled"
                    );
                } else {
                    tracing::debug!(
                        device_id = device.0,
                        "No guided touchscreen calibration session to cancel"
                    );
                }
            }
            TouchscreenCommand::ResetCalibration { device } => {
                if !state.compositor.reset_touchscreen_calibration(device) {
                    tracing::warn!(
                        device_id = device.0,
                        "Touchscreen calibration reset was rejected"
                    );
                } else {
                    tracing::info!(device_id = device.0, "Reset touchscreen calibration");
                }
            }
            TouchscreenCommand::AssignOutput { device, output } => {
                let Some(output_id) = state.display_inventory.output_id(output) else {
                    tracing::warn!(
                        device_id = device.0,
                        display_id = output.0,
                        "Ignoring touchscreen assignment to an unknown display"
                    );
                    continue;
                };
                if !state
                    .compositor
                    .assign_touchscreen_output(device, output_id)
                {
                    tracing::warn!(
                        device_id = device.0,
                        display_id = output.0,
                        "Touchscreen output assignment was rejected"
                    );
                } else {
                    tracing::info!(
                        device_id = device.0,
                        display_id = output.0,
                        "Assigned touchscreen output"
                    );
                }
            }
            TouchscreenCommand::UnassignOutput { device } => {
                if !state.compositor.unassign_touchscreen_output(device) {
                    tracing::warn!(
                        device_id = device.0,
                        "Touchscreen output unassignment was rejected"
                    );
                } else {
                    tracing::info!(
                        device_id = device.0,
                        "Removed touchscreen output assignment"
                    );
                }
            }
        }
    }
}

/// Applies Shell pen-profile updates to the compositor's device-scoped store.
#[cfg(feature = "drm")]
pub(super) fn apply_pending_pen_settings(state: &mut WaylandState) {
    while let Ok(command) = state.pen_settings_receiver.try_recv() {
        let Some(descriptor) = state.compositor.pointing_devices().device(command.device) else {
            tracing::debug!(
                device_id = command.device.0,
                "Ignoring pen settings for an unknown device"
            );
            continue;
        };
        if descriptor.kind != aurea_desktop_api::input::InputDeviceKind::Tablet {
            tracing::debug!(
                device_id = command.device.0,
                "Ignoring pen settings for a non-tablet device"
            );
            continue;
        }
        if !state
            .compositor
            .set_pen_settings(command.device, command.settings)
        {
            tracing::warn!(
                device_id = command.device.0,
                "Pen settings profile was rejected"
            );
            continue;
        }
        tracing::info!(device_id = command.device.0, "Applied live pen preferences");
    }
}

/// Reapplies acceleration profiles after libseat reactivates the input session.
/// libinput may reset device configuration while a different VT owns the seat.
pub(super) fn reapply_pointer_acceleration(state: &mut WaylandState) {
    let mouse_ids = state
        .linux_input_devices
        .device_ids()
        .into_iter()
        .filter(|id| {
            state
                .compositor
                .pointing_devices()
                .device(*id)
                .is_some_and(|d| d.kind == aurea_desktop_api::input::InputDeviceKind::Mouse)
        })
        .collect::<Vec<_>>();
    for id in mouse_ids {
        let settings = state.compositor.pointer_settings_for(id);
        if state.linux_input_devices.configure_pointer(id, settings) {
            tracing::info!(
                device_id = id.0,
                "Restored mouse acceleration after session activation"
            );
        }
    }
}

/// Drains shell requests and applies them to the connected mouse immediately.
/// Live handles remain available for preference updates and session restoration.
pub(super) fn apply_pending_pointer_settings(state: &mut WaylandState) {
    while let Ok(command) = state.pointer_settings_receiver.try_recv() {
        let Some(descriptor) = state.compositor.pointing_devices().device(command.device) else {
            tracing::debug!(
                device_id = command.device.0,
                "Ignoring pointer settings for an unknown device"
            );
            continue;
        };
        if descriptor.kind != aurea_desktop_api::input::InputDeviceKind::Mouse {
            tracing::debug!(
                device_id = command.device.0,
                kind = ?descriptor.kind,
                "Ignoring mouse settings for a non-mouse device"
            );
            continue;
        }
        if !state
            .compositor
            .set_pointer_device_settings(command.device, command.settings)
        {
            tracing::warn!(
                device_id = command.device.0,
                "Pointer settings profile was rejected"
            );
            continue;
        }
        if !state.linux_input_devices.contains(command.device) {
            tracing::warn!(
                device_id = command.device.0,
                "Mouse has no live libinput handle"
            );
            continue;
        };
        let _ = state
            .linux_input_devices
            .configure_pointer(command.device, command.settings);
        tracing::info!(
            device_id = command.device.0,
            profile = ?command.settings.profile(),
            speed = command.settings.speed(),
            "Applied live mouse preferences to libinput"
        );
    }
}

/// Applies global desktop pointer behavior preferences from the shell.
pub(super) fn apply_pending_desktop_pointer_behavior(state: &mut WaylandState) {
    while let Ok(command) = state.desktop_pointer_behavior_receiver.try_recv() {
        if let Err(error) = state.desktop_pointer_behavior_store.set(command.settings) {
            tracing::warn!(%error, "Could not persist desktop pointer behavior preferences; keeping previous setting");
            continue;
        }
        state
            .compositor
            .set_desktop_double_click_interval_ms(command.settings.double_click_interval_ms());
        tracing::info!(
            interval_ms = command.settings.double_click_interval_ms(),
            "Applied global desktop pointer behavior preferences"
        );
    }
}

/// Registers the seat's libinput source with Calloop.
pub(super) fn register_input_backend(
    loop_handle: &LoopHandle<'_, WaylandState>,
    session: &DrmSession,
) -> io::Result<()> {
    let backend = session
        .create_input_backend()
        .map_err(|error| io::Error::other(error.to_string()))?;

    loop_handle
        .insert_source(backend, |event, _, state| {
            native_dispatch::dispatch(event, state);
            state.synchronize_tablet_publications();
        })
        .map_err(|error| io::Error::other(error.to_string()))?;

    eprintln!("AureaOS native libinput backend registered in Calloop event loop");
    Ok(())
}
