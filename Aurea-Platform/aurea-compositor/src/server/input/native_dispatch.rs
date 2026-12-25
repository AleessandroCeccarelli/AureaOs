// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-native input ingress dispatch.

use aurea_desktop_api::input::keyboard::{
    KeyboardIdentificationOutcome, KeyboardIdentificationState,
};
use aurea_desktop_api::input::{
    InputDeviceId, InputDeviceKind, InputDeviceProvider, InputEvent as AureaInputEvent,
    InputEventEnvelope,
};
use aurea_input_linux::LinuxInputMessage;
use aurea_input_linux::{XkbKeymap, compile_xkb_keymap};

use crate::compositor::input_coordination::TouchpadGesture;
use crate::input::pointing;

fn refresh_keyboard_identification_prompt(state: &mut WaylandState) {
    let mut pending = state
        .keyboard_identifications
        .iter()
        .filter_map(|(device, assistant)| {
            matches!(
                assistant.state(),
                KeyboardIdentificationState::AwaitingKey(_)
            )
            .then_some(*device)
        })
        .collect::<Vec<_>>();
    pending.sort_by_key(|device| device.0);

    let presentation = pending.first().and_then(|device| {
        let keyboard = state
            .compositor
            .keyboard_layout_settings_snapshot()
            .physical_keyboards
            .iter()
            .find(|keyboard| keyboard.device == *device)?;
        state
            .keyboard_identifications
            .get(device)?
            .presentation(&keyboard.name)
    });
    state
        .compositor
        .set_keyboard_identification_presentation(presentation);
}
use super::super::state::WaylandState;

/// Dispatches ordered native ingress messages after validating session state.
///
/// The envelope's device generation is retained at this boundary. Lifecycle
/// messages are handled here; ordinary samples are deliberately not forwarded
/// to the legacy Smithay dispatcher.
pub(crate) fn dispatch(envelope: InputEventEnvelope<LinuxInputMessage>, state: &mut WaylandState) {
    if !state.session_active {
        return;
    }

    let instance = envelope.device();
    let sequence = envelope.sequence();
    let (_event_device, _, _, message) = envelope.into_parts();
    match message {
        LinuxInputMessage::DeviceAdded { mut device, id } => {
            if id != InputDeviceId(instance.key.device_id) {
                tracing::warn!(
                    device_id = id.0,
                    "Rejected native input add with mismatched runtime identity"
                );
                return;
            }
            if state
                .native_input_generation_highwater
                .get(&id)
                .is_some_and(|generation| *generation >= instance.generation)
                || state
                    .native_input_instances
                    .get(&id)
                    .is_some_and(|current| current.key != instance.key)
            {
                tracing::warn!(
                    device_id = id.0,
                    generation = instance.generation,
                    "Rejected stale or duplicate native input device generation"
                );
                return;
            }
            state
                .native_input_generation_highwater
                .insert(id, instance.generation);
            state.native_input_instances.insert(id, instance);
            state.native_input_sequences.insert(id, sequence);

            if device.has_capability(input::DeviceCapability::Keyboard) {
                let identity = aurea_input_linux::keyboard_persistent_identity(&device);
                let saved_geometry = identity
                    .as_deref()
                    .and_then(|identity| state.compositor.saved_keyboard_geometry(identity));
                state.compositor.register_physical_keyboard(
                    id,
                    device.name().to_string(),
                    saved_geometry,
                    identity.clone(),
                );
                // Each physical keyboard owns an independent XKB state machine.
                // Use the active AureaOS layout; never guess a layout when Settings
                // has not published one yet.
                if let Some(layout) = state
                    .compositor
                    .keyboard_layout_settings_snapshot()
                    .active
                    .as_ref()
                    .map(|selection| selection.active.clone())
                {
                    match compile_xkb_keymap(&layout).and_then(XkbKeymap::into_state) {
                        Ok(keyboard) => {
                            state.native_xkb_keyboards.insert(id, keyboard);
                        }
                        Err(error) => {
                            state.native_xkb_keyboards.remove(&id);
                            tracing::warn!(
                                device_id = id.0,
                                layout = %layout.layout(),
                                ?error,
                                "Could not initialize native XKB state for keyboard"
                            );
                        }
                    }
                } else {
                    state.native_xkb_keyboards.remove(&id);
                    tracing::debug!(
                        device_id = id.0,
                        "Native XKB state deferred until an active layout is published"
                    );
                }
                if state.native_xkb_seat.is_none()
                    && let Some(layout) = state
                        .compositor
                        .keyboard_layout_settings_snapshot()
                        .active
                        .as_ref()
                        .map(|selection| selection.active.clone())
                {
                    match compile_xkb_keymap(&layout).and_then(XkbKeymap::into_state) {
                        Ok(seat_keyboard) => state.native_xkb_seat = Some(seat_keyboard),
                        Err(error) => tracing::warn!(
                            layout = %layout.layout(),
                            ?error,
                            "Could not initialize shared logical-seat XKB state"
                        ),
                    }
                }

                if let Some(identity) = identity {
                    state.keyboard_persistent_identities.insert(id, identity);
                } else {
                    state.keyboard_persistent_identities.remove(&id);
                }

                if let Some(geometry) = saved_geometry {
                    if let Some(mut identification) = state.keyboard_identifications.remove(&id) {
                        let _ = identification.device_disconnected(id);
                    }
                    state
                        .compositor
                        .update_physical_keyboard_geometry(id, geometry);
                } else {
                    let mut identification = aurea_input::KeyboardIdentificationAssistant::new();
                    identification.begin(id);
                    state.keyboard_identifications.insert(id, identification);
                }
                refresh_keyboard_identification_prompt(state);
            }

            if let Some(descriptor) =
                aurea_input_linux::describe(&device, crate::input::pointing::tablet_model_metadata)
            {
                state
                    .compositor
                    .register_pointing_device(descriptor.clone());

                // Tablet protocol ownership starts in AureaOS, independently
                // of the Linux provider's device handle.
                if matches!(
                    descriptor.kind,
                    InputDeviceKind::Tablet | InputDeviceKind::TabletPad
                ) {
                    state.native_tablet_protocol.add_device(descriptor.clone());
                }
                if descriptor.kind == InputDeviceKind::TabletPad {
                    // Capture physical controls while the live libinput handle
                    // is still available; never infer topology from the model name.
                    let topology = aurea_input_linux::describe_tablet_pad(&device);
                    if topology.is_none() {
                        tracing::warn!(
                            device_id = id.0,
                            "Tablet pad detected without readable physical mode-group topology"
                        );
                    }
                    state.native_tablet_protocol.add_pad_device(id, topology);
                }

                // The Linux provider retains the single canonical device handle.
                // All hardware configuration and session restoration use this registry.
                if let Some(previous) = state.linux_input_devices.insert(id, device.clone()) {
                    tracing::warn!(
                        device_id = id.0,
                        "Replaced an existing provider-owned input handle"
                    );
                    drop(previous);
                }

                if descriptor.kind == InputDeviceKind::Touchpad {
                    let settings = state.compositor.touchpad_settings_for(id);
                    if let Some(report) = state.linux_input_devices.configure_touchpad(id, settings)
                    {
                        state.compositor.record_touchpad_configuration(id, report);
                        if !report.has_failures() {
                            state.applied_touchpad_settings.mark_applied(id, settings);
                        }
                    }
                } else {
                    state.applied_touchpad_settings.remove(id);
                }

                if descriptor.kind == InputDeviceKind::Mouse {
                    let settings = state.compositor.pointer_settings_for(id);
                    let _ = state.linux_input_devices.configure_pointer(id, settings);
                }

                state.compositor.sync_touchscreen_capability();
                tracing::info!(
                    device_id = id.0,
                    generation = instance.generation,
                    kind = ?descriptor.kind,
                    name = %descriptor.name,
                    "Registered device through AureaOS native input ingress"
                );
            }
        }
        LinuxInputMessage::DeviceRemoved { device, id } => {
            if id != InputDeviceId(instance.key.device_id) {
                tracing::warn!(
                    device_id = id.0,
                    "Rejected native input removal with mismatched runtime identity"
                );
                return;
            }
            if state.native_input_instances.get(&id) != Some(&instance)
                || state
                    .native_input_sequences
                    .get(&id)
                    .is_some_and(|last| sequence <= *last)
            {
                tracing::debug!(
                    device_id = id.0,
                    generation = instance.generation,
                    sequence = sequence.0,
                    "Rejected stale or out-of-order native input removal"
                );
                return;
            }

            // Retire this keyboard's held keys before dropping its XKB state.
            // Only transitions whose final physical owner disappeared are emitted
            // by the logical seat aggregator.
            for keycode in state.native_keyboard_seat.remove_device(id) {
                if let Some(seat_keyboard) = state.native_xkb_seat.as_mut() {
                    let _ = seat_keyboard
                        .update_key(keycode, aurea_input_linux::XkbKeyDirection::Released);
                }
                let modifiers_after = state
                    .native_xkb_seat
                    .as_ref()
                    .map(aurea_input_linux::XkbKeyboardState::modifier_snapshot)
                    .unwrap_or_default();
                if state.native_xkb_seat.is_some() {
                    state.compositor.handle_native_keyboard_input(
                        keycode.into(),
                        crate::compositor::keyboard::AureaKeyState::Released,
                        0,
                        modifiers_after,
                    );
                }
                tracing::trace!(
                    device_id = id.0,
                    evdev_keycode = keycode,
                    "Released logical seat key after physical keyboard disconnect"
                );
            }
            state.compositor.unregister_physical_keyboard(id);
            state.compositor.remove_tablet_pad_state(id);
            state.native_tablet_protocol.remove_device(id);
            state.compositor.remove_tablet_tool_state(id);
            state.native_xkb_keyboards.remove(&id);
            state.keyboard_persistent_identities.remove(&id);
            if let Some(mut identification) = state.keyboard_identifications.remove(&id) {
                let _ = identification.device_disconnected(id);
            }
            refresh_keyboard_identification_prompt(state);

            let descriptor = state.compositor.pointing_devices().device(id);
            if descriptor.as_ref().is_some_and(|descriptor| {
                matches!(
                    descriptor.kind,
                    InputDeviceKind::Tablet | InputDeviceKind::TabletPad
                )
            }) {
                state.compositor.remove_tablet_device(&device);
            }

            state.compositor.disconnect_pointing_device(id);
            state.applied_touchpad_settings.remove(id);
            state.linux_input_devices.remove(id);
            state.compositor.sync_touchscreen_capability();
            state.native_input_instances.remove(&id);
            state.native_input_sequences.remove(&id);
            tracing::info!(
                device_id = id.0,
                generation = instance.generation,
                "Retired device through AureaOS native input ingress"
            );
        }
        LinuxInputMessage::Input(event) => {
            if state
                .native_input_instances
                .get(&InputDeviceId(instance.key.device_id))
                != Some(&instance)
                || state
                    .native_input_sequences
                    .get(&InputDeviceId(instance.key.device_id))
                    .is_some_and(|last| sequence <= *last)
            {
                tracing::debug!(
                    device_id = instance.key.device_id,
                    generation = instance.generation,
                    sequence = sequence.0,
                    "Rejected stale or out-of-order native input sample"
                );
                return;
            }
            state
                .native_input_sequences
                .insert(InputDeviceId(instance.key.device_id), sequence);

            let device_id = InputDeviceId(instance.key.device_id);
            let event_time = match event {
                AureaInputEvent::KeyboardKey { timestamp, .. }
                | AureaInputEvent::PointerMotion { timestamp, .. }
                | AureaInputEvent::PointerButton { timestamp, .. }
                | AureaInputEvent::PointerAxis { timestamp, .. }
                | AureaInputEvent::TouchDown { timestamp, .. }
                | AureaInputEvent::TouchMotion { timestamp, .. }
                | AureaInputEvent::TouchUp { timestamp, .. }
                | AureaInputEvent::TouchCancel { timestamp }
                | AureaInputEvent::TouchFrame { timestamp }
                | AureaInputEvent::Gesture { timestamp, .. }
                | AureaInputEvent::TabletTool { timestamp, .. } => timestamp.0,
                AureaInputEvent::TabletPad(pad) => pad.timestamp().0,
            };
            let wayland_time = (event_time / 1_000) as u32;

            // AureaOS owns both per-device XKB interpretation and logical
            // seat key ownership. Wayland delivery remains on the existing
            // Smithay seat adapter until the complete seat cutover.
            if let AureaInputEvent::KeyboardKey {
                key_code,
                state: key_state,
                ..
            } = event
            {
                let Some(keyboard) = state.native_xkb_keyboards.get_mut(&device_id) else {
                    tracing::debug!(
                        device_id = device_id.0,
                        "Ignoring native key transition until this keyboard has an XKB keymap"
                    );
                    return;
                };
                // Validate the evdev-to-XKB translation before mutating seat
                // ownership. This keeps malformed keycodes from becoming stuck.
                if key_code.checked_add(8).is_none() {
                    tracing::debug!(
                        device_id = device_id.0,
                        evdev_keycode = key_code,
                        "Rejected native keyboard transition with an invalid keycode"
                    );
                    return;
                }
                let pressed = key_state == aurea_desktop_api::input::Inputcrate::compositor::pointer_button::AureaPointerButtonState::Pressed;
                let is_repeat = pressed && state.native_keyboard_seat.owns_key(device_id, key_code);
                let direction = if pressed {
                    aurea_input_linux::XkbKeyDirection::Pressed
                } else {
                    aurea_input_linux::XkbKeyDirection::Released
                };
                // Resolve the per-device XKB transition before changing seat
                // ownership. If XKB rejects it, no pressed-key ownership is left
                // behind. A physical repeat only reads the current symbol.
                let physical_key_event = if is_repeat {
                    keyboard.key_event(key_code)
                } else {
                    keyboard.update_key(key_code, direction)
                };
                let Some(physical_key_event) = physical_key_event else {
                    tracing::debug!(
                        device_id = device_id.0,
                        evdev_keycode = key_code,
                        "Could not resolve native keyboard transition in XKB"
                    );
                    return;
                };
                let transition = state.native_keyboard_seat.update(
                    device_id,
                    physical_key_event.evdev_keycode,
                    pressed,
                );

                // Only first logical presses and final logical releases mutate
                // the shared XKB machine. Duplicate physical ownership must not
                // toggle modifiers or lock keys a second time. `Repeat` is
                // deliberately not forwarded: Smithay owns the Wayland keyboard
                // repeat timer and advertises repeat_info to clients. Forwarding
                // synthetic repeat presses here would create duplicate repeats.
                let logical_key_event = match transition {
                    aurea_input::KeyboardTransition::Pressed => {
                        state.native_xkb_seat.as_mut().and_then(|seat| {
                            seat.update_key(
                                physical_key_event.evdev_keycode,
                                aurea_input_linux::XkbKeyDirection::Pressed,
                            )
                        })
                    }
                    aurea_input::KeyboardTransition::Released => {
                        state.native_xkb_seat.as_mut().and_then(|seat| {
                            seat.update_key(
                                physical_key_event.evdev_keycode,
                                aurea_input_linux::XkbKeyDirection::Released,
                            )
                        })
                    }
                    _ => state
                        .native_xkb_seat
                        .as_ref()
                        .and_then(|seat| seat.key_event(physical_key_event.evdev_keycode)),
                };
                let modifiers = state
                    .native_xkb_seat
                    .as_ref()
                    .map(aurea_input_linux::XkbKeyboardState::modifier_snapshot)
                    .unwrap_or_default();
                if let Some(key_event) = logical_key_event {
                    match transition {
                        aurea_input::KeyboardTransition::Pressed => {
                            state.compositor.handle_native_keyboard_input(
                                key_event.evdev_keycode.into(),
                                crate::compositor::keyboard::AureaKeyState::Pressed,
                                wayland_time,
                                modifiers,
                            );
                        }
                        aurea_input::KeyboardTransition::Released => {
                            state.compositor.handle_native_keyboard_input(
                                key_event.evdev_keycode.into(),
                                crate::compositor::keyboard::AureaKeyState::Released,
                                wayland_time,
                                modifiers,
                            );
                        }
                        _ => {}
                    }
                    tracing::trace!(
                        device_id = device_id.0,
                        evdev_keycode = key_event.evdev_keycode,
                        xkb_keycode = key_event.xkb_keycode,
                        keysym = key_event.keysym,
                        text = %key_event.text,
                        shift = modifiers.shift,
                        control = modifiers.control,
                        alt = modifiers.alt,
                        logo = modifiers.logo,
                        caps_lock = modifiers.caps_lock,
                        num_lock = modifiers.num_lock,
                        ?transition,
                        "Updated shared AureaOS logical-seat XKB state"
                    );
                } else {
                    tracing::debug!(
                        device_id = device_id.0,
                        evdev_keycode = physical_key_event.evdev_keycode,
                        ?transition,
                        "Logical keyboard transition has no shared XKB state"
                    );
                }
                return;
            }

            // Physical buttons retain AureaOS mappings and ownership tracking;
            // only the final protocol state is adapted at this boundary.
            if let AureaInputEvent::PointerButton {
                button_code,
                state: button_state,
                ..
            } = event
            {
                if state
                    .compositor
                    .pointing_devices()
                    .device(device_id)
                    .is_none()
                {
                    return;
                }
                let pressed = button_state == aurea_desktop_api::input::InputButtonState::Pressed;
                if state
                    .compositor
                    .pointing_devices()
                    .device(device_id)
                    .is_some_and(|descriptor| descriptor.kind == InputDeviceKind::Mouse)
                {
                    let _ = state
                        .compositor
                        .record_observed_pointer_auxiliary_button(device_id, button_code);
                }
                let Some(mapped_button) =
                    state
                        .compositor
                        .resolve_pointer_button_event(device_id, button_code, pressed)
                else {
                    return;
                };
                state.compositor.track_pointer_button(
                    device_id,
                    button_code,
                    mapped_button,
                    pressed,
                );
                state.compositor.handle_pointer_button(
                    device_id,
                    button_code,
                    mapped_button,
                    if pressed {
                        ButtonState::Pressed
                    } else {
                        crate::compositor::pointer_button::AureaPointerButtonState::Released
                    },
                    wayland_time,
                );
                return;
            }

            // Native scroll data is translated at the compositor boundary.
            if let AureaInputEvent::PointerAxis { axis, .. } = event {
                if state
                    .compositor
                    .pointing_devices()
                    .device(device_id)
                    .is_none()
                {
                    return;
                }
                let mut horizontal = axis.horizontal;
                let mut vertical = axis.vertical;
                let mut horizontal_v120 = axis.horizontal_v120.map(f64::from);
                let mut vertical_v120 = axis.vertical_v120.map(f64::from);
                state.compositor.track_pointer_scroll(
                    device_id,
                    horizontal.unwrap_or(0.0),
                    vertical.unwrap_or(0.0),
                    horizontal_v120,
                    vertical_v120,
                    match axis.source {
                        aurea_desktop_api::input::InputAxisSource::Wheel => {
                            crate::input::providers::ScrollSource::Wheel
                        }
                        aurea_desktop_api::input::InputAxisSource::Finger => {
                            crate::input::providers::ScrollSource::Finger
                        }
                        aurea_desktop_api::input::InputAxisSource::Continuous => {
                            crate::input::providers::ScrollSource::Continuous
                        }
                        aurea_desktop_api::input::InputAxisSource::WheelTilt => {
                            crate::input::providers::ScrollSource::WheelTilt
                        }
                        aurea_desktop_api::input::InputAxisSource::Unknown => {
                            crate::input::providers::ScrollSource::Wheel
                        }
                    },
                    match axis.horizontal_direction {
                        aurea_desktop_api::input::InputAxisDirection::Identical => {
                            crate::input::providers::ScrollDirection::Identical
                        }
                        aurea_desktop_api::input::InputAxisDirection::Inverted => {
                            crate::input::providers::ScrollDirection::Inverted
                        }
                    },
                    match axis.vertical_direction {
                        aurea_desktop_api::input::InputAxisDirection::Identical => {
                            crate::input::providers::ScrollDirection::Identical
                        }
                        aurea_desktop_api::input::InputAxisDirection::Inverted => {
                            crate::input::providers::ScrollDirection::Inverted
                        }
                    },
                );
                // Detect wheel resolution from the raw normalized sample,
                // before per-device policy scales values for client delivery.
                let high_resolution =
                    [horizontal_v120, vertical_v120]
                        .into_iter()
                        .flatten()
                        .any(|value| {
                            let value = value.abs();
                            value > f64::EPSILON
                                && (value < 120.0 || (value % 120.0).abs() > f64::EPSILON)
                        });
                if state
                    .compositor
                    .pointing_devices()
                    .device(device_id)
                    .is_some_and(|descriptor| descriptor.kind == InputDeviceKind::Mouse)
                {
                    let settings = state.compositor.pointer_settings_for(device_id);
                    let output = aurea_input::MouseScrollManager::apply(
                        settings,
                        aurea_input::MouseScrollInput {
                            horizontal,
                            vertical,
                            horizontal_v120,
                            vertical_v120,
                            horizontal_direction: match axis.horizontal_direction {
                                aurea_desktop_api::input::InputAxisDirection::Identical => {
                                    aurea_input::MouseScrollDirection::Identical
                                }
                                aurea_desktop_api::input::InputAxisDirection::Inverted => {
                                    aurea_input::MouseScrollDirection::Inverted
                                }
                            },
                            vertical_direction: match axis.vertical_direction {
                                aurea_desktop_api::input::InputAxisDirection::Identical => {
                                    aurea_input::MouseScrollDirection::Identical
                                }
                                aurea_desktop_api::input::InputAxisDirection::Inverted => {
                                    aurea_input::MouseScrollDirection::Inverted
                                }
                            },
                        },
                    );
                    horizontal = output.horizontal;
                    vertical = output.vertical;
                    horizontal_v120 = output.horizontal_v120;
                    vertical_v120 = output.vertical_v120;
                }
                if state.compositor.record_observed_scroll_capabilities(
                    device_id,
                    horizontal.is_some(),
                    vertical.is_some(),
                    high_resolution,
                ) {
                    state.compositor.request_all_output_frames();
                }
                state.compositor.handle_pointer_axis(
                    horizontal,
                    vertical,
                    horizontal_v120,
                    vertical_v120,
                    axis.source,
                    axis.horizontal_direction,
                    axis.vertical_direction,
                    wayland_time,
                );
                return;
            }

            // Native relative pointer motion now enters the same AureaOS
            // compositor policy path as the former provider adapter. Device
            // identity and ordering have already been validated above.
            if let AureaInputEvent::PointerMotion {
                timestamp,
                delta_x,
                delta_y,
                unaccelerated_delta_x,
                unaccelerated_delta_y,
            } = event
            {
                let device_id = InputDeviceId(instance.key.device_id);
                if state
                    .compositor
                    .pointing_devices()
                    .device(device_id)
                    .is_none()
                {
                    tracing::debug!(
                        device_id = device_id.0,
                        "Ignoring pointer motion from an unregistered pointing device"
                    );
                    return;
                }

                if ![
                    delta_x,
                    delta_y,
                    unaccelerated_delta_x,
                    unaccelerated_delta_y,
                ]
                .into_iter()
                .all(f64::is_finite)
                {
                    tracing::warn!(
                        device_id = device_id.0,
                        sequence = sequence.0,
                        "Discarded non-finite native pointer motion"
                    );
                    return;
                }

                if state
                    .compositor
                    .pointing_devices()
                    .device(device_id)
                    .is_some_and(|descriptor| descriptor.kind == InputDeviceKind::Touchpad)
                {
                    let settings = state.compositor.touchpad_settings_for(device_id);
                    if state
                        .applied_touchpad_settings
                        .needs_apply(device_id, settings)
                    {
                        let report = state
                            .linux_input_devices
                            .configure_touchpad(device_id, settings);
                        if let Some(report) = report {
                            state
                                .compositor
                                .record_touchpad_configuration(device_id, report);
                            if !report.has_failures() {
                                state
                                    .applied_touchpad_settings
                                    .mark_applied(device_id, settings);
                            }
                        }
                    }
                } else if state
                    .compositor
                    .pointing_devices()
                    .device(device_id)
                    .is_some_and(|descriptor| descriptor.kind == InputDeviceKind::Mouse)
                {
                    let settings = state.compositor.pointer_settings_for(device_id);
                    let _ = state
                        .linux_input_devices
                        .configure_pointer(device_id, settings);
                }

                state.compositor.track_pointer_motion(
                    device_id,
                    (delta_x, delta_y),
                    (unaccelerated_delta_x, unaccelerated_delta_y),
                );
                state.compositor.handle_pointer_motion(
                    device_id,
                    (delta_x, delta_y),
                    (unaccelerated_delta_x, unaccelerated_delta_y),
                    (timestamp.0 / 1_000) as u32,
                );
                return;
            }

            // Gesture lifecycle and interpretation are owned by AureaOS.
            // Only recognized touchpads may begin or update these sequences;
            // malformed/non-finite updates are rejected before reaching policy.
            if let AureaInputEvent::Gesture {
                timestamp,
                kind,
                phase,
                fingers,
                delta_x,
                delta_y,
                scale,
                angle_delta_degrees,
                cancelled,
            } = event
            {
                if !state
                    .compositor
                    .pointing_devices()
                    .device(device_id)
                    .is_some_and(|descriptor| descriptor.kind == InputDeviceKind::Touchpad)
                {
                    return;
                }
                let time = (timestamp.0 / 1_000) as u32;
                let gesture = match kind {
                    aurea_desktop_api::input::InputGestureKind::Swipe => TouchpadGesture::Swipe,
                    aurea_desktop_api::input::InputGestureKind::Pinch => TouchpadGesture::Pinch,
                    aurea_desktop_api::input::InputGestureKind::Hold => TouchpadGesture::Hold,
                };
                match (kind, phase) {
                    (_, aurea_desktop_api::input::InputGesturePhase::Begin) => {
                        let sample = match kind {
                            aurea_desktop_api::input::InputGestureKind::Swipe => {
                                crate::input::providers::touchpad::TouchpadSample::SwipeBegin {
                                    fingers,
                                }
                            }
                            aurea_desktop_api::input::InputGestureKind::Pinch => {
                                crate::input::providers::touchpad::TouchpadSample::PinchBegin {
                                    fingers,
                                }
                            }
                            aurea_desktop_api::input::InputGestureKind::Hold => {
                                crate::input::providers::touchpad::TouchpadSample::HoldBegin {
                                    fingers,
                                }
                            }
                        };
                        if state
                            .compositor
                            .begin_touchpad_gesture(device_id, gesture, sample)
                        {
                            let accepted = match kind {
                                aurea_desktop_api::input::InputGestureKind::Swipe => state
                                    .compositor
                                    .handle_swipe_begin(device_id, fingers, time),
                                aurea_desktop_api::input::InputGestureKind::Pinch => state
                                    .compositor
                                    .handle_pinch_begin(device_id, fingers, time),
                                aurea_desktop_api::input::InputGestureKind::Hold => {
                                    state.compositor.handle_hold_begin(device_id, fingers, time)
                                }
                            };
                            if !accepted {
                                state.compositor.cancel_touchpad_gesture(device_id, gesture);
                            }
                        }
                    }
                    (
                        aurea_desktop_api::input::InputGestureKind::Swipe,
                        aurea_desktop_api::input::InputGesturePhase::Update,
                    ) => {
                        let (Some(dx), Some(dy)) = (delta_x, delta_y) else {
                            return;
                        };
                        if !dx.is_finite() || !dy.is_finite() {
                            return;
                        }
                        if state.compositor.update_touchpad_gesture(
                            device_id,
                            gesture,
                            crate::input::providers::touchpad::TouchpadSample::SwipeUpdate {
                                delta_x: dx,
                                delta_y: dy,
                            },
                        ) {
                            state
                                .compositor
                                .handle_swipe_update(device_id, dx, dy, time);
                        }
                    }
                    (
                        aurea_desktop_api::input::InputGestureKind::Pinch,
                        aurea_desktop_api::input::InputGesturePhase::Update,
                    ) => {
                        let (Some(dx), Some(dy), Some(scale), Some(rotation)) =
                            (delta_x, delta_y, scale, angle_delta_degrees)
                        else {
                            return;
                        };
                        if ![dx, dy, scale, rotation].into_iter().all(f64::is_finite)
                            || scale <= 0.0
                        {
                            return;
                        }
                        if state.compositor.update_touchpad_gesture(
                            device_id,
                            gesture,
                            crate::input::providers::touchpad::TouchpadSample::PinchUpdate {
                                scale,
                                rotation,
                            },
                        ) {
                            state
                                .compositor
                                .handle_pinch_update(device_id, dx, dy, scale, rotation, time);
                        }
                    }
                    (
                        aurea_desktop_api::input::InputGestureKind::Hold,
                        aurea_desktop_api::input::InputGesturePhase::Update,
                    ) => {
                        // libinput hold gestures have Begin/End only. Never
                        // synthesize an update for a provider event that does not exist.
                        tracing::trace!(
                            device_id = device_id.0,
                            "Ignored unsupported native hold gesture update"
                        );
                    }
                    (_, aurea_desktop_api::input::InputGesturePhase::End) => {
                        let was_cancelled = cancelled.unwrap_or(false);
                        let accepted = match kind {
                            aurea_desktop_api::input::InputGestureKind::Swipe => state
                                .compositor
                                .handle_swipe_end(device_id, was_cancelled, time),
                            aurea_desktop_api::input::InputGestureKind::Pinch => state
                                .compositor
                                .handle_pinch_end(device_id, was_cancelled, time),
                            aurea_desktop_api::input::InputGestureKind::Hold => state
                                .compositor
                                .handle_hold_end(device_id, was_cancelled, time),
                        };
                        if accepted {
                            state.compositor.finish_touchpad_gesture(
                                device_id,
                                gesture,
                                was_cancelled,
                            );
                        } else {
                            state.compositor.cancel_touchpad_gesture(device_id, gesture);
                        }
                    }
                }
                return;
            }

            // Absolute touchscreen contacts are routed from the normalized
            // AureaOS event contract. The compositor performs calibration,
            // output mapping, slot ownership and Wayland focus delivery.
            let touchscreen = state
                .compositor
                .pointing_devices()
                .device(device_id)
                .is_some_and(|descriptor| descriptor.kind == InputDeviceKind::Touchscreen);
            if touchscreen {
                match event {
                    AureaInputEvent::TouchDown {
                        timestamp,
                        slot,
                        x,
                        y,
                    } => {
                        if let Some((width, height)) =
                            state.compositor.touchscreen_extent(device_id)
                        {
                            if x.is_finite() && y.is_finite() {
                                state.compositor.handle_touch_down(
                                    device_id,
                                    slot,
                                    x * f64::from(width.saturating_sub(1)),
                                    y * f64::from(height.saturating_sub(1)),
                                    (timestamp.0 / 1_000) as u32,
                                );
                            }
                        }
                        return;
                    }
                    AureaInputEvent::TouchMotion {
                        timestamp,
                        slot,
                        x,
                        y,
                    } => {
                        if let Some((width, height)) =
                            state.compositor.touchscreen_extent(device_id)
                        {
                            if x.is_finite() && y.is_finite() {
                                state.compositor.handle_touch_motion(
                                    device_id,
                                    slot,
                                    x * f64::from(width.saturating_sub(1)),
                                    y * f64::from(height.saturating_sub(1)),
                                    (timestamp.0 / 1_000) as u32,
                                );
                            }
                        }
                        return;
                    }
                    AureaInputEvent::TouchUp { timestamp, slot } => {
                        state.compositor.handle_touch_up(
                            device_id,
                            slot,
                            (timestamp.0 / 1_000) as u32,
                        );
                        return;
                    }
                    AureaInputEvent::TouchCancel { timestamp } => {
                        state
                            .compositor
                            .handle_touch_cancel(device_id, (timestamp.0 / 1_000) as u32);
                        return;
                    }
                    AureaInputEvent::TouchFrame { .. } => {
                        state.compositor.handle_touch_frame();
                        return;
                    }
                    _ => {}
                }
            }

            // Pen/tool lifecycle is owned by AureaOS policy before protocol adaptation.
            if let AureaInputEvent::TabletTool {
                timestamp,
                kind,
                tool_serial,
                tool_id,
                hardware_serial,
                hardware_id_wacom,
                has_pressure,
                has_tilt,
                tool_type,
                button_code,
                button_state,
                x,
                y,
                pressure,
                distance,
                tilt_x,
                tilt_y,
                rotation_degrees,
                slider,
                wheel_delta_degrees,
                ..
            } = event
            {
                // Wayland tablet-v2 timestamps are milliseconds; the input contract is microseconds.
                let timestamp_ms = timestamp.0 / 1_000;
                if !state
                    .compositor
                    .pointing_devices()
                    .device(device_id)
                    .is_some_and(|descriptor| descriptor.kind == InputDeviceKind::Tablet)
                {
                    return;
                }
                let id = aurea_input::TabletToolId {
                    device: device_id,
                    serial: tool_serial,
                    tool_id,
                };
                let metadata = aurea_input::TabletToolMetadata {
                    tool_type,
                    hardware_serial,
                    hardware_id_wacom,
                    has_pressure,
                    has_tilt,
                };
                let metadata_changed = state.compositor.register_native_tablet_tool(id, metadata);
                let protocol_metadata_changed =
                    state.native_tablet_protocol.register_tool(id, metadata);
                let displaced_source = match kind {
                    aurea_desktop_api::input::InputTabletEventKind::ProximityIn => {
                        state.compositor.claim_native_tablet_source(id)
                    }
                    aurea_desktop_api::input::InputTabletEventKind::ProximityOut => {
                        state.compositor.release_native_tablet_source(id);
                        None
                    }
                    _ => None,
                };
                if let Some(previous) = displaced_source {
                    let _ = state.compositor.apply_tablet_tool_transition(
                        previous,
                        aurea_desktop_api::input::InputTabletEventKind::ProximityOut,
                        None,
                    );
                    state
                        .native_tablet_protocol
                        .proximity_out(previous, timestamp_ms);
                    tracing::debug!(
                        previous_device = previous.device.0,
                        previous_serial = previous.serial,
                        previous_tool_id = previous.tool_id,
                        "Transferred native pen source ownership to another tablet"
                    );
                }
                let button = button_code.zip(button_state);
                let transition = state
                    .compositor
                    .apply_tablet_tool_transition(id, kind, button);
                let sample = aurea_input::TabletToolSample {
                    x,
                    y,
                    axes: aurea_input::TabletAxisSample {
                        pressure_changed: pressure.is_some(),
                        pressure: pressure.unwrap_or(0.0),
                        distance_changed: distance.is_some(),
                        distance: distance.unwrap_or(0.0),
                        tilt_changed: tilt_x.is_some() && tilt_y.is_some(),
                        tilt_x: tilt_x.unwrap_or(0.0),
                        tilt_y: tilt_y.unwrap_or(0.0),
                        rotation_changed: rotation_degrees.is_some(),
                        rotation_degrees: rotation_degrees.unwrap_or(0.0),
                        slider_changed: slider.is_some(),
                        slider: slider.unwrap_or(0.0),
                        wheel_changed: wheel_delta_degrees.is_some(),
                        wheel_delta_degrees: wheel_delta_degrees.unwrap_or(0.0),
                        wheel_delta_discrete: 0.0,
                    },
                };
                let update = state.compositor.apply_native_tablet_sample(id, sample);
                match kind {
                    aurea_desktop_api::input::InputTabletEventKind::ProximityIn => {
                        state.native_tablet_protocol.proximity_in(id, timestamp_ms);
                    }
                    aurea_desktop_api::input::InputTabletEventKind::ProximityOut => {
                        state.native_tablet_protocol.proximity_out(id, timestamp_ms);
                    }
                    aurea_desktop_api::input::InputTabletEventKind::TipDown => {
                        state.native_tablet_protocol.set_tip(id, timestamp_ms, true);
                    }
                    aurea_desktop_api::input::InputTabletEventKind::TipUp => {
                        state
                            .native_tablet_protocol
                            .set_tip(id, timestamp_ms, false);
                    }
                    aurea_desktop_api::input::InputTabletEventKind::Button => {
                        if let Some((button, state_value)) = button {
                            state.native_tablet_protocol.set_button(
                                id,
                                timestamp_ms,
                                button,
                                state_value,
                            );
                        }
                    }
                    aurea_desktop_api::input::InputTabletEventKind::Axis => {
                        if let Some(update) = update {
                            state
                                .native_tablet_protocol
                                .apply_sample(id, timestamp_ms, update);
                        }
                    }
                }
                tracing::trace!(
                    device_id = device_id.0,
                    tool_serial,
                    tool_id,
                    sample_accepted = update.is_some(),
                    x = ?update.and_then(|value| value.position.x),
                    y = ?update.and_then(|value| value.position.y),
                    pressure = ?update.and_then(|value| value.axes.pressure),
                    distance = ?update.and_then(|value| value.axes.distance),
                    tilt = ?update.and_then(|value| value.axes.tilt),
                    rotation = ?update.and_then(|value| value.axes.rotation_degrees),
                    slider = ?update.and_then(|value| value.axes.slider),
                    wheel = ?update.and_then(|value| value.axes.wheel),
                    "Validated native tablet coordinates and axes with AureaOS policy"
                );
                tracing::trace!(
                    device_id = device_id.0,
                    tool_serial,
                    tool_id,
                    sequence = sequence.0,
                    metadata_changed,
                    protocol_metadata_changed,
                    transition = ?transition,
                    "Applied tablet-tool lifecycle through AureaOS input policy"
                );
                return;
            }

            // Tablet-pad validation, state and ordered events are owned by
            // AureaOS; no third-party tablet dispatcher receives this sample.
            if let AureaInputEvent::TabletPad(pad) = event {
                if !state
                    .compositor
                    .pointing_devices()
                    .device(device_id)
                    .is_some_and(|descriptor| {
                        descriptor.kind == InputDeviceKind::TabletPad
                            || descriptor.kind == InputDeviceKind::Tablet
                    })
                {
                    return;
                }
                // Keep the compositor's device-scoped tablet policy state in
                // sync with the protocol event queue. The two owners have
                // different responsibilities: policy validates semantic pad
                // transitions; the native protocol manager preserves ordered
                // wire events for the eventual per-client resource dispatcher.
                let policy_transition = state
                    .compositor
                    .apply_tablet_pad_event(device_id, pad.clone());
                let accepted = state.native_tablet_protocol.apply_pad_event(device_id, pad);
                tracing::trace!(
                    device_id = device_id.0,
                    sequence = sequence.0,
                    ?policy_transition,
                    accepted,
                    "Applied tablet-pad sample to AureaOS policy and native protocol state"
                );
                return;
            }

            // Other normalized event families remain queued for dedicated
            // policy adapters; they are never sent back to Smithay's backend.
            tracing::trace!(
                device_id = instance.key.device_id,
                generation = instance.generation,
                sequence = sequence.0,
                event = ?event,
                "Native input sample awaiting AureaOS policy dispatch"
            );
        }
    }
}
