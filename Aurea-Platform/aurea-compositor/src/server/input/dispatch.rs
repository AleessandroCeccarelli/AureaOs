// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dispatches libinput events to the compositor's input subsystems.

use smithay::backend::{
    input::{
        AbsolutePositionEvent, Axis, AxisRelativeDirection, Event, GestureBeginEvent, GestureEndEvent,
        GesturePinchUpdateEvent as BackendPinchUpdateEvent,
        GestureSwipeUpdateEvent as BackendSwipeUpdateEvent, InputEvent, KeyboardKeyEvent,
        PointerAxisEvent, PointerButtonEvent, PointerMotionEvent, SwitchToggleEvent, TouchEvent,
    },
    libinput::LibinputInputBackend,
};

use aurea_desktop_api::input::{InputDeviceId, InputDeviceProvider};
use sha2::{Digest, Sha256};

use crate::compositor::input_coordination::TouchpadGesture;
use crate::input::pointing;

use super::super::state::WaylandState;
use super::{refresh_touchpad_settings, wayland_time};

/// Produces a stable, privacy-preserving keyboard identity. Runtime event IDs,
/// display names and serial numbers are deliberately excluded.
fn keyboard_persistent_identity(device: &smithay::reexports::input::Device) -> Option<String> {
    let physical_path = udev::Device::from_subsystem_sysname(
        "input".to_string(),
        device.sysname().to_string(),
    ).ok().and_then(|udev_device| {
        udev_device.property_value("ID_PATH")
            .map(|value| value.to_string_lossy().into_owned())
    }).or_else(|| {
        let path = std::path::Path::new("/sys/class/input")
            .join(device.sysname()).join("device");
        let resolved = std::fs::canonicalize(path).ok()?;
        Some(resolved.parent()?.parent()?.to_string_lossy().into_owned())
    })?;
    let mut digest = Sha256::new();
    digest.update(device.id_vendor().to_le_bytes());
    digest.update(device.id_product().to_le_bytes());
    digest.update(physical_path.as_bytes());
    let hash = digest.finalize();
    Some(format!("keyboard:{:04x}:{:04x}:{}", device.id_vendor(), device.id_product(),
        hash.iter().map(|byte| format!("{byte:02x}")).collect::<String>()))
}

fn is_registered_pointing_device(state: &WaylandState, device: InputDeviceId) -> bool {
    state.compositor.pointing_devices().device(device).is_some()
}

/// Tablet-tool events belong only to devices exposing a pen/tool interface.
/// A pad-only device remains inventoried for future pad support, but must not
/// create native pen tools if a stale or misclassified tool event is queued.
fn is_registered_tablet_tool_device(state: &WaylandState, device: InputDeviceId) -> bool {
    state
        .compositor
        .pointing_devices()
        .device(device)
        .is_some_and(|descriptor| {
            descriptor.kind == aurea_desktop_api::input::InputDeviceKind::Tablet
        })
}


/// Publishes the next pending keyboard-identification prompt without dropping
/// other connected keyboards' independent identification state.
fn refresh_keyboard_identification_prompt(state: &mut WaylandState) {
    let mut pending = state.keyboard_identifications.iter()
        .filter_map(|(device, assistant)| {
            matches!(
                assistant.state(),
                aurea_desktop_api::input::keyboard::KeyboardIdentificationState::AwaitingKey(_)
            ).then_some(*device)
        })
        .collect::<Vec<_>>();
    pending.sort_by_key(|device| device.0);

    let presentation = pending.first().and_then(|device| {
        let keyboard = state.compositor.keyboard_layout_settings_snapshot()
            .physical_keyboards.iter()
            .find(|keyboard| keyboard.device == *device)?;
        state.keyboard_identifications.get(device)?
            .presentation(&keyboard.name)
    });
    state.compositor.set_keyboard_identification_presentation(presentation);
}

pub(super) fn dispatch_input_event(
    event: InputEvent<LibinputInputBackend>,
    state: &mut WaylandState,
) {
    // Do not forward stale or queued input while libseat has paused this
    // compositor session (for example, after switching to another VT).
    if !state.session_active {
        return;
    }

    match event {
        InputEvent::DeviceAdded { mut device } => {
            let device_id = pointing::id_for(&device);
            if device.has_capability(smithay::reexports::input::DeviceCapability::Keyboard) {
                let identity = keyboard_persistent_identity(&device);
                let saved_geometry = identity.as_deref()
                    .and_then(|identity| state.compositor.saved_keyboard_geometry(identity));
                state.compositor.register_physical_keyboard(
                    device_id,
                    device.name().to_string(),
                    saved_geometry,
                    identity.clone(),
                );
                if saved_geometry.is_none() {
                    // Keep one independent assistant per keyboard. The desktop
                    // shows one prompt at a time, but connecting another device
                    // must not discard an earlier keyboard's pending identification.
                    let mut identification = aurea_input::KeyboardIdentificationAssistant::new();
                    identification.begin(device_id);
                    state.keyboard_identifications.insert(device_id, identification);
                    refresh_keyboard_identification_prompt(state);
                    tracing::info!(device_id = device_id.0, name = %device.name(), "Presented guided identification for unrecognized keyboard");
                } else if let Some(geometry) = saved_geometry {
                    // A device may be re-announced under the same runtime ID
                    // after metadata refresh. A previously pending assistant
                    // must not survive once its durable geometry is restored.
                    if let Some(mut identification) = state.keyboard_identifications.remove(&device_id) {
                        let _ = identification.device_disconnected(device_id);
                    }
                    state.compositor.update_physical_keyboard_geometry(device_id, geometry);
                    refresh_keyboard_identification_prompt(state);
                    tracing::debug!(device_id = device_id.0, ?geometry, "Restored saved physical keyboard geometry");
                }
            }
            eprintln!(
                "AureaOS input: device added name={:?} sysname={:?} id={} pointer={} touch={} gesture={} tablet_tool={} tablet_pad={}",
                device.name(),
                device.sysname(),
                device_id.0,
                device.has_capability(smithay::reexports::input::DeviceCapability::Pointer),
                device.has_capability(smithay::reexports::input::DeviceCapability::Touch),
                device.has_capability(smithay::reexports::input::DeviceCapability::Gesture),
                device.has_capability(smithay::reexports::input::DeviceCapability::TabletTool),
                device.has_capability(smithay::reexports::input::DeviceCapability::TabletPad),
            );
            eprintln!(
                "AureaOS input: touchpad indicators tap_fingers={} disable_while_typing_available={}",
                device.config_tap_finger_count(),
                device.config_dwt_is_available()
            );
            if let Some(descriptor) = aurea_input_linux::describe(&device, crate::input::pointing::tablet_model_metadata) {
                eprintln!(
                    "AureaOS input: pointing device classified kind={:?} name={:?} id={}",
                    descriptor.kind, descriptor.name, descriptor.id.0
                );
                tracing::info!(
                    device = %descriptor.name,
                    kind = ?descriptor.kind,
                    id = descriptor.id.0,
                    "Pointing device connected"
                );
                state
                    .compositor
                    .register_pointing_device(descriptor.clone());

                // Registration restores the saved physical-device profile.
                // Configure only after that restore, so the device never
                // receives a transient default profile before its preferences.
                let touchpad_report =
                    if descriptor.kind == aurea_desktop_api::input::InputDeviceKind::Touchpad {
                        let settings = state.compositor.touchpad_settings_for(device_id);
                        let report = pointing::configure_touchpad(&mut device, settings);
                        if let Some(report) = report {
                            tracing::info!(
                                device_id = device_id.0,
                                ?report,
                                "Applied restored touchpad preferences"
                            );
                            if !report.has_failures() {
                                state
                                    .applied_touchpad_settings
                                    .mark_applied(device_id, settings);
                            }
                        }
                        report
                    } else {
                        None
                    };

                // Apply the effective acceleration profile as soon as the
                // physical pointer is discovered, before its first motion.
                // Runtime preference commands update the live mouse handle;
                // session reactivation reapplies the profile if libinput reset it.
                if matches!(
                    descriptor.kind,
                    aurea_desktop_api::input::InputDeviceKind::Mouse
                ) {
                    let settings = state.compositor.pointer_settings_for(device_id);
                    crate::input::pointer_acceleration::apply(&mut device, settings);
                }

                if descriptor.kind == aurea_desktop_api::input::InputDeviceKind::Touchpad {
                    state.touchpad_devices.insert(device_id, device.clone());
                } else {
                    // DeviceAdded may refresh an existing sysname with a new
                    // classification. Drop touchpad-only runtime state then.
                    state.touchpad_devices.remove(&device_id);
                    state.applied_touchpad_settings.remove(device_id);
                }
                if descriptor.kind == aurea_desktop_api::input::InputDeviceKind::Mouse {
                    state.mouse_devices.insert(device_id, device.clone());
                } else {
                    state.mouse_devices.remove(&device_id);
                }
                if let Some(report) = touchpad_report {
                    state
                        .compositor
                        .record_touchpad_configuration(device_id, report);
                }
                state.compositor.sync_touchscreen_capability();
            } else if state
                .compositor
                .pointing_devices()
                .device(device_id)
                .is_some()
            {
                // A sysname can be re-announced with capabilities that no
                // longer describe a supported pointing device. Retire the
                // previous registration instead of leaving stale seat state.
                tracing::info!(
                    id = device_id.0,
                    "Re-announced device is no longer a supported pointing device"
                );
                state.compositor.disconnect_pointing_device(device_id);
                state.applied_touchpad_settings.remove(device_id);
                state.touchpad_devices.remove(&device_id);
                state.mouse_devices.remove(&device_id);
                state.compositor.sync_touchscreen_capability();
            }
        }
        InputEvent::DeviceRemoved { device } => {
            eprintln!(
                "AureaOS input: device removed name={:?} sysname={:?}",
                device.name(),
                device.sysname()
            );
            // Use the descriptor captured at DeviceAdded, not capabilities
            // re-read from the removal event: libinput may already have
            // withdrawn tablet metadata when DeviceRemoved is delivered.
            let id = pointing::id_for(&device);
            // Keyboard capabilities may already be withdrawn by libinput at
            // DeviceRemoved time. Unregister is idempotent and harmless for
            // non-keyboards, so always retire this runtime ID from the inventory.
            state.compositor.unregister_physical_keyboard(id);
            if let Some(mut identification) = state.keyboard_identifications.remove(&id) {
                let _ = identification.device_disconnected(id);
                tracing::info!(device_id = id.0, "Cancelled keyboard identification because its device was removed");
            }
            refresh_keyboard_identification_prompt(state);
            let descriptor = state.compositor.pointing_devices().device(id);
            if descriptor.as_ref().is_some_and(|registered| {
                matches!(
                    registered.kind,
                    aurea_desktop_api::input::InputDeviceKind::Tablet
                        | aurea_desktop_api::input::InputDeviceKind::TabletPad
                )
            }) {
                // A pad-only device still belongs to the tablet seat lifecycle,
                // even though Smithay 0.7 does not expose pad input events.
                state.compositor.remove_tablet_device(&device);
            }

            if let Some(descriptor) = descriptor {
                tracing::info!(
                    device = %descriptor.name,
                    id = id.0,
                    "Pointing device disconnected"
                );
            } else {
                tracing::debug!(id = id.0, "Unregistered input device removed");
            }

            // Cancel active protocol/input state before dropping the device
            // descriptor. This keeps cleanup independent of inventory lookups
            // and ensures held buttons/contacts are released while the seat is live.
            state.compositor.disconnect_pointing_device(id);
            state.applied_touchpad_settings.remove(id);
            state.touchpad_devices.remove(&id);
            state.mouse_devices.remove(&id);
            state.compositor.sync_touchscreen_capability();
        }
        InputEvent::Keyboard { event } => {
            let device_id = pointing::id_for(&event.device());
            let pressed = event.state() == smithay::backend::input::KeyState::Pressed;
            let key_code = event.key_code();
            // Only the keyboard named by the visible prompt may complete
            // the guided check. Other keyboards continue normal typing until
            // their own prompt becomes active.
            let identification_outcome = if state.compositor.keyboard_identification_device()
                == Some(device_id)
            {
                state.keyboard_identifications.get_mut(&device_id)
                    .and_then(|assistant| {
                        assistant.observe_key(
                            device_id,
                            key_code.raw(),
                            pressed,
                            &aurea_input_linux::LinuxKeyboardGeometryDetector,
                        )
                    })
            } else {
                None
            };

            if let Some(outcome) = identification_outcome {
                // Retire only the assistant that completed; another connected
                // keyboard may still be waiting for its own identification.
                state.keyboard_identifications.remove(&device_id);
                refresh_keyboard_identification_prompt(state);
                match outcome {
                    aurea_desktop_api::input::keyboard::KeyboardIdentificationOutcome::GeometryDetected(geometry) => {
                        state.compositor.update_physical_keyboard_geometry(device_id, geometry);
                        if let Some(identity) = keyboard_persistent_identity(&event.device()) {
                            if let Err(error) = state.compositor.save_keyboard_geometry(identity, geometry) {
                                tracing::warn!(device_id = device_id.0, %error, "Could not persist physical keyboard geometry");
                            }
                        } else {
                            tracing::debug!(device_id = device_id.0, "Keyboard has no reliable persistent identity; geometry will not be saved");
                        }
                        tracing::info!(device_id = device_id.0, ?geometry, "Detected physical keyboard geometry");
                    }
                    aurea_desktop_api::input::keyboard::KeyboardIdentificationOutcome::NeedsManualSelection => {
                        tracing::info!(device_id = device_id.0, "Keyboard geometry requires manual selection");
                        state.compositor.open_keyboard_settings();
                    }
                    aurea_desktop_api::input::keyboard::KeyboardIdentificationOutcome::Cancelled => {}
                }
                // The identifying key is consumed by the system and must not
                // be delivered to the focused application.
                return;
            }

            state.compositor.handle_keyboard_input(
                key_code,
                event.state(),
                wayland_time(event.time()),
            );
        }
        InputEvent::PointerMotionAbsolute { event } => {
            if !is_registered_pointing_device(state, pointing::id_for(&event.device())) {
                return;
            }
            // A single enabled output is selected automatically. On multi-
            // output desktops, the device must have an explicit output mapping.
            state.compositor.handle_pointer_motion_absolute(
                pointing::id_for(&event.device()),
                &event,
                wayland_time(event.time()),
            );
        }
        InputEvent::PointerMotion { event } => {
            let delta = event.delta();
            let unaccelerated_delta = event.delta_unaccel();

            let mut device = event.device();
            let device_id = pointing::id_for(&device);
            if !is_registered_pointing_device(state, device_id) {
                return;
            }
            refresh_touchpad_settings(state, &mut device);

            // The System Settings surface can update the compositor-owned
            // per-device profile directly. Reconcile here so a changed profile
            // reaches libinput on the next real motion, without forcing a
            // device reconfiguration when the current values already match.
            if state
                .compositor
                .pointing_devices()
                .device(device_id)
                .is_some_and(|descriptor| {
                    descriptor.kind == aurea_desktop_api::input::InputDeviceKind::Mouse
                })
            {
                let settings = state.compositor.pointer_settings_for(device_id);
                crate::input::pointer_acceleration::apply(&mut device, settings);
            }

            state.compositor.track_pointer_motion(
                device_id,
                (delta.x, delta.y),
                (unaccelerated_delta.x, unaccelerated_delta.y),
            );
            state.compositor.handle_pointer_motion(
                device_id,
                delta,
                unaccelerated_delta,
                wayland_time(event.time()),
            );
        }
        InputEvent::PointerButton { event } => {
            let mut device = event.device();
            let device_id = pointing::id_for(&device);
            if !is_registered_pointing_device(state, device_id) {
                return;
            }
            refresh_touchpad_settings(state, &mut device);
            let pressed = event.state() == smithay::backend::input::ButtonState::Pressed;
            if state
                .compositor
                .pointing_devices()
                .device(device_id)
                .is_some_and(|descriptor| {
                    descriptor.kind == aurea_desktop_api::input::InputDeviceKind::Mouse
                })
            {
                // Settings lists only auxiliary buttons this device has actually emitted.
                let _ = state
                    .compositor
                    .record_observed_pointer_auxiliary_button(device_id, event.button_code());
            }
            let Some(mapped_button) = state.compositor.resolve_pointer_button_event(
                device_id,
                event.button_code(),
                pressed,
            ) else {
                return;
            };
            state.compositor.track_pointer_button(
                device_id,
                event.button_code(),
                mapped_button,
                pressed,
            );
            state.compositor.handle_pointer_button(
                device_id,
                event.button_code(),
                mapped_button,
                event.state(),
                wayland_time(event.time()),
            );
        }
        InputEvent::PointerAxis { event } => {
            let mut device = event.device();
            if !is_registered_pointing_device(state, pointing::id_for(&device)) {
                return;
            }
            refresh_touchpad_settings(state, &mut device);
            let device_id = pointing::id_for(&device);
            let mut horizontal = event.amount(Axis::Horizontal);
            let mut vertical = event.amount(Axis::Vertical);
            let mut horizontal_v120 = event.amount_v120(Axis::Horizontal);
            let mut vertical_v120 = event.amount_v120(Axis::Vertical);
            let mut horizontal_direction = event.relative_direction(Axis::Horizontal);
            let mut vertical_direction = event.relative_direction(Axis::Vertical);
            // Provider observation records the physical libinput sample before
            // per-mouse speed/natural-scroll policy transforms client delivery.
            state.compositor.track_pointer_scroll(
                device_id,
                horizontal.unwrap_or(0.0),
                vertical.unwrap_or(0.0),
                horizontal_v120,
                vertical_v120,
                match event.source() {
                    smithay::backend::input::AxisSource::Wheel => crate::input::providers::ScrollSource::Wheel,
                    smithay::backend::input::AxisSource::Finger => crate::input::providers::ScrollSource::Finger,
                    smithay::backend::input::AxisSource::Continuous => crate::input::providers::ScrollSource::Continuous,
                    smithay::backend::input::AxisSource::WheelTilt => crate::input::providers::ScrollSource::WheelTilt,
                },
                match horizontal_direction {
                    AxisRelativeDirection::Identical => crate::input::providers::ScrollDirection::Identical,
                    AxisRelativeDirection::Inverted => crate::input::providers::ScrollDirection::Inverted,
                },
                match vertical_direction {
                    AxisRelativeDirection::Identical => crate::input::providers::ScrollDirection::Identical,
                    AxisRelativeDirection::Inverted => crate::input::providers::ScrollDirection::Inverted,
                },
            );
            // Detect hardware resolution from the raw libinput increment, before
            // user speed preferences scale the values sent to Wayland clients.
            let high_resolution = [horizontal_v120, vertical_v120]
                .into_iter()
                .flatten()
                .any(|value| {
                    let value = value.abs();
                    value > f64::EPSILON
                        && (value < 120.0 || (value % 120.0).abs() > f64::EPSILON)
                });
            // Mouse wheel policy is resolved by Aurea Input. Smithay types stay
            // in this adapter and are converted only at the protocol boundary.
            if state.compositor.pointing_devices().device(device_id).is_some_and(|descriptor| {
                descriptor.kind == aurea_desktop_api::input::InputDeviceKind::Mouse
            }) {
                let settings = state.compositor.pointer_settings_for(device_id);
                let output = aurea_input::MouseScrollManager::apply(
                    settings,
                    aurea_input::MouseScrollInput {
                        horizontal,
                        vertical,
                        horizontal_v120,
                        vertical_v120,
                        horizontal_direction: match horizontal_direction {
                            AxisRelativeDirection::Identical => aurea_input::MouseScrollDirection::Identical,
                            AxisRelativeDirection::Inverted => aurea_input::MouseScrollDirection::Inverted,
                        },
                        vertical_direction: match vertical_direction {
                            AxisRelativeDirection::Identical => aurea_input::MouseScrollDirection::Identical,
                            AxisRelativeDirection::Inverted => aurea_input::MouseScrollDirection::Inverted,
                        },
                    },
                );
                horizontal = output.horizontal;
                vertical = output.vertical;
                horizontal_v120 = output.horizontal_v120;
                vertical_v120 = output.vertical_v120;
                horizontal_direction = match output.horizontal_direction {
                    aurea_input::MouseScrollDirection::Identical => AxisRelativeDirection::Identical,
                    aurea_input::MouseScrollDirection::Inverted => AxisRelativeDirection::Inverted,
                };
                vertical_direction = match output.vertical_direction {
                    aurea_input::MouseScrollDirection::Identical => AxisRelativeDirection::Identical,
                    aurea_input::MouseScrollDirection::Inverted => AxisRelativeDirection::Inverted,
                };
            }
            if state
                .compositor
                .pointing_devices()
                .device(device_id)
                .is_some_and(|descriptor| {
                    descriptor.kind == aurea_desktop_api::input::InputDeviceKind::Mouse
                })
            {
                if state.compositor.record_observed_scroll_capabilities(
                    device_id,
                    horizontal.is_some(),
                    vertical.is_some(),
                    high_resolution,
                ) {
                    state.compositor.request_all_output_frames();
                }
            }
            state.compositor.handle_pointer_axis(
                horizontal,
                vertical,
                horizontal_v120,
                vertical_v120,
                event.source(),
                horizontal_direction,
                vertical_direction,
                wayland_time(event.time()),
            );
        }
        InputEvent::GestureSwipeBegin { event } => {
            let mut input_device = event.device();
            if !is_registered_pointing_device(state, pointing::id_for(&input_device)) {
                return;
            }
            refresh_touchpad_settings(state, &mut input_device);
            let device = pointing::id_for(&input_device);
            if state.compositor.begin_touchpad_gesture(
                device,
                TouchpadGesture::Swipe,
                crate::input::providers::touchpad::TouchpadSample::SwipeBegin {
                    fingers: event.fingers(),
                },
            ) && !state.compositor.handle_swipe_begin(
                device,
                event.fingers(),
                wayland_time(event.time()),
            ) {
                state
                    .compositor
                    .cancel_touchpad_gesture(device, TouchpadGesture::Swipe);
            }
        }
        InputEvent::GestureSwipeUpdate { event } => {
            let mut input_device = event.device();
            if !is_registered_pointing_device(state, pointing::id_for(&input_device)) {
                return;
            }
            refresh_touchpad_settings(state, &mut input_device);
            let device = pointing::id_for(&input_device);
            if state.compositor.update_touchpad_gesture(
                device,
                TouchpadGesture::Swipe,
                crate::input::providers::touchpad::TouchpadSample::SwipeUpdate {
                    delta_x: event.delta_x(),
                    delta_y: event.delta_y(),
                },
            ) {
                state.compositor.handle_swipe_update(
                    device,
                    event.delta_x(),
                    event.delta_y(),
                    wayland_time(event.time()),
                );
            }
        }
        InputEvent::GestureSwipeEnd { event } => {
            let mut input_device = event.device();
            if !is_registered_pointing_device(state, pointing::id_for(&input_device)) {
                return;
            }
            refresh_touchpad_settings(state, &mut input_device);
            let device = pointing::id_for(&input_device);
            if state.compositor.handle_swipe_end(
                device,
                event.cancelled(),
                wayland_time(event.time()),
            ) {
                state.compositor.finish_touchpad_gesture(
                    device,
                    TouchpadGesture::Swipe,
                    event.cancelled(),
                );
            }
        }
        InputEvent::GesturePinchBegin { event } => {
            let mut input_device = event.device();
            if !is_registered_pointing_device(state, pointing::id_for(&input_device)) {
                return;
            }
            refresh_touchpad_settings(state, &mut input_device);
            let device = pointing::id_for(&input_device);
            if state.compositor.begin_touchpad_gesture(
                device,
                TouchpadGesture::Pinch,
                crate::input::providers::touchpad::TouchpadSample::PinchBegin {
                    fingers: event.fingers(),
                },
            ) && !state.compositor.handle_pinch_begin(
                device,
                event.fingers(),
                wayland_time(event.time()),
            ) {
                state
                    .compositor
                    .cancel_touchpad_gesture(device, TouchpadGesture::Pinch);
            }
        }
        InputEvent::GesturePinchUpdate { event } => {
            let mut input_device = event.device();
            if !is_registered_pointing_device(state, pointing::id_for(&input_device)) {
                return;
            }
            refresh_touchpad_settings(state, &mut input_device);
            let device = pointing::id_for(&input_device);
            if state.compositor.update_touchpad_gesture(
                device,
                TouchpadGesture::Pinch,
                crate::input::providers::touchpad::TouchpadSample::PinchUpdate {
                    scale: event.scale(),
                    rotation: event.rotation(),
                },
            ) {
                state.compositor.handle_pinch_update(
                    device,
                    event.delta_x(),
                    event.delta_y(),
                    event.scale(),
                    event.rotation(),
                    wayland_time(event.time()),
                );
            }
        }
        InputEvent::GesturePinchEnd { event } => {
            let mut input_device = event.device();
            if !is_registered_pointing_device(state, pointing::id_for(&input_device)) {
                return;
            }
            refresh_touchpad_settings(state, &mut input_device);
            let device = pointing::id_for(&input_device);
            if state.compositor.handle_pinch_end(
                device,
                event.cancelled(),
                wayland_time(event.time()),
            ) {
                state.compositor.finish_touchpad_gesture(
                    device,
                    TouchpadGesture::Pinch,
                    event.cancelled(),
                );
            }
        }
        InputEvent::GestureHoldBegin { event } => {
            let mut input_device = event.device();
            if !is_registered_pointing_device(state, pointing::id_for(&input_device)) {
                return;
            }
            refresh_touchpad_settings(state, &mut input_device);
            let device = pointing::id_for(&input_device);
            if state.compositor.begin_touchpad_gesture(
                device,
                TouchpadGesture::Hold,
                crate::input::providers::touchpad::TouchpadSample::HoldBegin {
                    fingers: event.fingers(),
                },
            ) && !state.compositor.handle_hold_begin(
                device,
                event.fingers(),
                wayland_time(event.time()),
            ) {
                state
                    .compositor
                    .cancel_touchpad_gesture(device, TouchpadGesture::Hold);
            }
        }
        InputEvent::GestureHoldEnd { event } => {
            let mut input_device = event.device();
            if !is_registered_pointing_device(state, pointing::id_for(&input_device)) {
                return;
            }
            refresh_touchpad_settings(state, &mut input_device);
            let device = pointing::id_for(&input_device);
            if state.compositor.handle_hold_end(
                device,
                event.cancelled(),
                wayland_time(event.time()),
            ) {
                state.compositor.finish_touchpad_gesture(
                    device,
                    TouchpadGesture::Hold,
                    event.cancelled(),
                );
            }
        }
        InputEvent::TouchDown { event } => {
            let device = pointing::id_for(&event.device());
            if !is_registered_pointing_device(state, device) {
                return;
            }
            if let Some((width, height)) = state.compositor.touchscreen_extent(device) {
                state.compositor.handle_touch_down(
                    device,
                    event.slot(),
                    event.x_transformed(width),
                    event.y_transformed(height),
                    wayland_time(event.time()),
                );
            }
        }
        InputEvent::TouchMotion { event } => {
            let device = pointing::id_for(&event.device());
            if !is_registered_pointing_device(state, device) {
                return;
            }
            if let Some((width, height)) = state.compositor.touchscreen_extent(device) {
                state.compositor.handle_touch_motion(
                    device,
                    event.slot(),
                    event.x_transformed(width),
                    event.y_transformed(height),
                    wayland_time(event.time()),
                );
            }
        }
        InputEvent::TouchUp { event } => {
            let device = pointing::id_for(&event.device());
            if !is_registered_pointing_device(state, device) {
                return;
            }
            state
                .compositor
                .handle_touch_up(device, event.slot(), wayland_time(event.time()));
        }
        InputEvent::TouchCancel { event } => {
            let device = pointing::id_for(&event.device());
            if !is_registered_pointing_device(state, device) {
                return;
            }
            state
                .compositor
                .handle_touch_cancel(device, wayland_time(event.time()));
        }
        InputEvent::TouchFrame { event } => {
            let device = pointing::id_for(&event.device());
            if !is_registered_pointing_device(state, device) {
                return;
            }
            state.compositor.handle_touch_frame();
        }
        InputEvent::SwitchToggle { event } => {
            // Lid and tablet-mode switches are reported by libinput, but their
            // system policy is owned by the session/power-management layer.
            tracing::info!(
                device = ?event.device().name(),
                switch = ?event.switch(),
                state = ?event.state(),
                "Input switch state changed"
            );
        }
        InputEvent::TabletToolProximity { event } => {
            // Tablet-tool events may already be queued when DeviceRemoved is
            // dispatched. Never let stale events recreate seat tablet/tool
            // state, and never treat a pad-only device as a pen tablet.
            if !is_registered_tablet_tool_device(state, pointing::id_for(&event.device())) {
                return;
            }
            state.compositor.handle_tablet_proximity(event);
        }
        InputEvent::TabletToolAxis { event } => {
            if !is_registered_tablet_tool_device(state, pointing::id_for(&event.device())) {
                return;
            }
            state.compositor.handle_tablet_axis(event);
        }
        InputEvent::TabletToolTip { event } => {
            if !is_registered_tablet_tool_device(state, pointing::id_for(&event.device())) {
                return;
            }
            state.compositor.handle_tablet_tip(event);
        }
        InputEvent::TabletToolButton { event } => {
            if !is_registered_tablet_tool_device(state, pointing::id_for(&event.device())) {
                return;
            }
            state.compositor.handle_tablet_button(event);
        }
        _ => {}
    }
}
