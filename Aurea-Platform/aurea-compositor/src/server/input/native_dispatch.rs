// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-native input ingress dispatch.

use aurea_desktop_api::input::{InputDeviceId, InputDeviceKind, InputEvent as AureaInputEvent, InputEventEnvelope};
use aurea_desktop_api::input::keyboard::{KeyboardIdentificationOutcome, KeyboardIdentificationState};
use aurea_input_linux::LinuxInputMessage;

use crate::input::pointing;
use smithay::utils::Point;

fn refresh_keyboard_identification_prompt(state: &mut WaylandState) {
    let mut pending = state.keyboard_identifications.iter()
        .filter_map(|(device, assistant)| {
            matches!(assistant.state(), KeyboardIdentificationState::AwaitingKey(_))
                .then_some(*device)
        })
        .collect::<Vec<_>>();
    pending.sort_by_key(|device| device.0);

    let presentation = pending.first().and_then(|device| {
        let keyboard = state.compositor.keyboard_layout_settings_snapshot()
            .physical_keyboards.iter()
            .find(|keyboard| keyboard.device == *device)?;
        state.keyboard_identifications.get(device)?.presentation(&keyboard.name)
    });
    state.compositor.set_keyboard_identification_presentation(presentation);
}
use super::super::state::WaylandState;

/// Dispatches ordered native ingress messages after validating session state.
///
/// The envelope's device generation is retained at this boundary. Lifecycle
/// messages are handled here; ordinary samples are deliberately not forwarded
/// to the legacy Smithay dispatcher.
pub(crate) fn dispatch(
    envelope: InputEventEnvelope<LinuxInputMessage>,
    state: &mut WaylandState,
) {
    if !state.session_active {
        return;
    }

    let instance = envelope.device();
    let sequence = envelope.sequence();
    let (_event_device, _, _, message) = envelope.into_parts();
    match message {
        LinuxInputMessage::DeviceAdded { mut device, id } => {
            if id != InputDeviceId(instance.key.device_id) {
                tracing::warn!(device_id = id.0, "Rejected native input add with mismatched runtime identity");
                return;
            }
            if state.native_input_generation_highwater.get(&id)
                .is_some_and(|generation| *generation >= instance.generation)
                || state.native_input_instances.get(&id)
                    .is_some_and(|current| current.key != instance.key)
            {
                tracing::warn!(
                    device_id = id.0,
                    generation = instance.generation,
                    "Rejected stale or duplicate native input device generation"
                );
                return;
            }
            state.native_input_generation_highwater.insert(id, instance.generation);
            state.native_input_instances.insert(id, instance);
            state.native_input_sequences.insert(id, sequence);

            if device.has_capability(input::DeviceCapability::Keyboard) {
                let identity = aurea_input_linux::keyboard_persistent_identity(&device);
                let saved_geometry = identity.as_deref()
                    .and_then(|identity| state.compositor.saved_keyboard_geometry(identity));
                state.compositor.register_physical_keyboard(
                    id,
                    device.name().to_string(),
                    saved_geometry,
                    identity.clone(),
                );
                if let Some(identity) = identity {
                    state.keyboard_persistent_identities.insert(id, identity);
                } else {
                    state.keyboard_persistent_identities.remove(&id);
                }

                if let Some(geometry) = saved_geometry {
                    if let Some(mut identification) = state.keyboard_identifications.remove(&id) {
                        let _ = identification.device_disconnected(id);
                    }
                    state.compositor.update_physical_keyboard_geometry(id, geometry);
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
                state.compositor.register_pointing_device(descriptor.clone());

                if descriptor.kind == InputDeviceKind::Touchpad {
                    let settings = state.compositor.touchpad_settings_for(id);
                    if let Some(report) = pointing::configure_touchpad(&mut device, settings) {
                        state.compositor.record_touchpad_configuration(id, report);
                        if !report.has_failures() {
                            state.applied_touchpad_settings.mark_applied(id, settings);
                        }
                    }
                    state.touchpad_devices.insert(id, device.clone());
                } else {
                    state.touchpad_devices.remove(&id);
                    state.applied_touchpad_settings.remove(id);
                }

                if descriptor.kind == InputDeviceKind::Mouse {
                    let settings = state.compositor.pointer_settings_for(id);
                    crate::input::pointer_acceleration::apply(&mut device, settings);
                    state.mouse_devices.insert(id, device);
                } else {
                    state.mouse_devices.remove(&id);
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
                tracing::warn!(device_id = id.0, "Rejected native input removal with mismatched runtime identity");
                return;
            }
            if state.native_input_instances.get(&id) != Some(&instance)
                || state.native_input_sequences.get(&id).is_some_and(|last| sequence <= *last)
            {
                tracing::debug!(
                    device_id = id.0,
                    generation = instance.generation,
                    sequence = sequence.0,
                    "Rejected stale or out-of-order native input removal"
                );
                return;
            }

            state.compositor.unregister_physical_keyboard(id);
            state.keyboard_persistent_identities.remove(&id);
            if let Some(mut identification) = state.keyboard_identifications.remove(&id) {
                let _ = identification.device_disconnected(id);
            }
            refresh_keyboard_identification_prompt(state);

            let descriptor = state.compositor.pointing_devices().device(id);
            if descriptor.as_ref().is_some_and(|descriptor| {
                matches!(descriptor.kind, InputDeviceKind::Tablet | InputDeviceKind::TabletPad)
            }) {
                state.compositor.remove_tablet_device(&device);
            }

            state.compositor.disconnect_pointing_device(id);
            state.applied_touchpad_settings.remove(id);
            state.touchpad_devices.remove(&id);
            state.mouse_devices.remove(&id);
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
            if state.native_input_instances.get(&InputDeviceId(instance.key.device_id))
                != Some(&instance)
                || state.native_input_sequences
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
            state.native_input_sequences.insert(
                InputDeviceId(instance.key.device_id),
                sequence,
            );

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
                if state.compositor.pointing_devices().device(device_id).is_none() {
                    tracing::debug!(
                        device_id = device_id.0,
                        "Ignoring pointer motion from an unregistered pointing device"
                    );
                    return;
                }

                if ![delta_x, delta_y, unaccelerated_delta_x, unaccelerated_delta_y]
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

                if state.compositor.pointing_devices().device(device_id).is_some_and(
                    |descriptor| descriptor.kind == InputDeviceKind::Touchpad,
                ) {
                    let settings = state.compositor.touchpad_settings_for(device_id);
                    if state.applied_touchpad_settings.needs_apply(device_id, settings) {
                        let report = state.touchpad_devices.get_mut(&device_id)
                            .and_then(|device| pointing::configure_touchpad(device, settings));
                        if let Some(report) = report {
                            state.compositor.record_touchpad_configuration(device_id, report);
                            if !report.has_failures() {
                                state.applied_touchpad_settings.mark_applied(device_id, settings);
                            }
                        }
                    }
                } else if state.compositor.pointing_devices().device(device_id).is_some_and(
                    |descriptor| descriptor.kind == InputDeviceKind::Mouse,
                ) {
                    let settings = state.compositor.pointer_settings_for(device_id);
                    if let Some(device) = state.mouse_devices.get_mut(&device_id) {
                        crate::input::pointer_acceleration::apply(device, settings);
                    }
                }

                let delta = Point::from((delta_x, delta_y));
                let unaccelerated_delta = Point::from((
                    unaccelerated_delta_x,
                    unaccelerated_delta_y,
                ));
                state.compositor.track_pointer_motion(
                    device_id,
                    (delta_x, delta_y),
                    (unaccelerated_delta_x, unaccelerated_delta_y),
                );
                state.compositor.handle_pointer_motion(
                    device_id,
                    delta,
                    unaccelerated_delta,
                    (timestamp.0 / 1_000) as u32,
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
