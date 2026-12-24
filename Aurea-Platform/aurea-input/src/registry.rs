// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Multi-device inventory and lifecycle notifications for pointing hardware.

use std::{
    collections::HashMap,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender},
    },
};

use aurea_desktop_api::input::{
    BackendInstanceId, DeviceInstanceId, DeviceRuntimeKey, InputDeviceDescriptor, InputDeviceEvent,
    InputDeviceId, InputDeviceKind, InputDeviceProvider, InputEventEnvelope, InputEventSequence,
    StandardInputCapability, TouchpadApplyReport,
};

use crate::lifecycle::{DeviceLifecycleManager, DeviceLifecycleTransition};

static NEXT_BACKEND_INSTANCE_ID: AtomicU64 = AtomicU64::new(1);

fn allocate_backend_instance_id() -> BackendInstanceId {
    let id = NEXT_BACKEND_INSTANCE_ID
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
            current.checked_add(1)
        })
        .expect("AureaOS Input backend instance identifier space exhausted");
    BackendInstanceId(id)
}

struct RegistryState {
    devices: HashMap<InputDeviceId, InputDeviceDescriptor>,
    instances: HashMap<InputDeviceId, DeviceInstanceId>,
    lifecycle: DeviceLifecycleManager,
    touchpad_reports: HashMap<InputDeviceId, TouchpadApplyReport>,
    event_sequencers: HashMap<InputDeviceId, crate::InputEventSequencer>,
    last_event_sequences: HashMap<InputDeviceId, InputEventSequence>,
    subscribers: Vec<Sender<InputDeviceEvent>>,
}

/// Hardware-neutral inventory for mouse, touchpad, touchscreen and tablet devices.
///
/// This service owns only descriptors, capability snapshots and lifecycle
/// notifications. It never stores backend handles or Wayland objects.
pub struct PointingDeviceService {
    backend_instance: BackendInstanceId,
    state: Mutex<RegistryState>,
}

impl Default for PointingDeviceService {
    fn default() -> Self {
        Self {
            backend_instance: allocate_backend_instance_id(),
            state: Mutex::new(RegistryState {
                devices: HashMap::new(),
                instances: HashMap::new(),
                lifecycle: DeviceLifecycleManager::new(),
                touchpad_reports: HashMap::new(),
                event_sequencers: HashMap::new(),
                last_event_sequences: HashMap::new(),
                subscribers: Vec::new(),
            }),
        }
    }
}

impl PointingDeviceService {
    /// Creates an empty pointing-device service.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds or refreshes a discovered pointing device.
    pub fn connect(&self, descriptor: InputDeviceDescriptor) -> bool {
        if !is_pointing_device(descriptor.kind) {
            return false;
        }

        let Ok(mut state) = self.state.lock() else {
            return false;
        };

        let key = DeviceRuntimeKey::new(self.backend_instance, descriptor.id.0);
        let already_active = state.lifecycle.active_instance(key).is_some();
        if !already_active {
            let instance = match state.lifecycle.connect(key) {
                DeviceLifecycleTransition::Connected(instance)
                | DeviceLifecycleTransition::Reconnected {
                    current: instance, ..
                } => instance,
                DeviceLifecycleTransition::GenerationExhausted
                | DeviceLifecycleTransition::Disconnected(_)
                | DeviceLifecycleTransition::UnknownDevice => return false,
            };
            state.instances.insert(descriptor.id, instance);
            // Each connection generation owns a fresh event sequence.
            state
                .event_sequencers
                .insert(descriptor.id, crate::InputEventSequencer::new());
            state.last_event_sequences.remove(&descriptor.id);
        }

        let event = if state.devices.contains_key(&descriptor.id) {
            InputDeviceEvent::CapabilitiesChanged(descriptor.clone())
        } else {
            InputDeviceEvent::Connected(descriptor.clone())
        };
        if descriptor.kind != InputDeviceKind::Touchpad {
            state.touchpad_reports.remove(&descriptor.id);
        }
        state.devices.insert(descriptor.id, descriptor);
        publish(&mut state, event);
        true
    }

    /// Removes a device and notifies subscribers when it was registered.
    pub fn disconnect(&self, id: InputDeviceId) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return false;
        };

        let Some(instance) = state.instances.get(&id).copied() else {
            return false;
        };
        if !matches!(
            state.lifecycle.disconnect(instance),
            DeviceLifecycleTransition::Disconnected(_)
        ) {
            return false;
        }
        state.instances.remove(&id);
        state.touchpad_reports.remove(&id);
        state.event_sequencers.remove(&id);
        state.last_event_sequences.remove(&id);
        if state.devices.remove(&id).is_none() {
            return false;
        }

        publish(&mut state, InputDeviceEvent::Disconnected(id));
        true
    }

    /// Adds capabilities only after the backend has observed the corresponding input.
    pub fn add_observed_capabilities(
        &self,
        id: InputDeviceId,
        capabilities: impl IntoIterator<Item = StandardInputCapability>,
    ) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        let Some(descriptor) = state.devices.get_mut(&id) else {
            return false;
        };
        let mut updated = descriptor.capabilities.clone();
        for capability in capabilities {
            updated = updated.with_capability(capability);
        }
        if updated == descriptor.capabilities {
            return false;
        }
        descriptor.capabilities = updated;
        let event = InputDeviceEvent::CapabilitiesChanged(descriptor.clone());
        publish(&mut state, event);
        true
    }

    /// Stores the latest configuration outcome for one registered touchpad.
    pub fn set_touchpad_report(&self, id: InputDeviceId, report: TouchpadApplyReport) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        if !state
            .devices
            .get(&id)
            .is_some_and(|device| device.kind == InputDeviceKind::Touchpad)
        {
            return false;
        }
        state.touchpad_reports.insert(id, report);
        publish(
            &mut state,
            InputDeviceEvent::TouchpadConfigurationChanged(id, report),
        );
        true
    }

    /// Returns the latest configuration outcome for one registered touchpad.
    pub fn touchpad_report(&self, id: InputDeviceId) -> Option<TouchpadApplyReport> {
        self.state.lock().ok()?.touchpad_reports.get(&id).copied()
    }

    /// Reports whether at least one device of the requested kind is connected.
    pub fn has_kind(&self, kind: InputDeviceKind) -> bool {
        self.state
            .lock()
            .map(|state| state.devices.values().any(|device| device.kind == kind))
            .unwrap_or(false)
    }

    /// Returns the generation-aware identity of a currently connected device.
    ///
    /// The identity is runtime-scoped and must not be persisted as hardware identity.
    pub fn instance_id(&self, id: InputDeviceId) -> Option<DeviceInstanceId> {
        self.state.lock().ok()?.instances.get(&id).copied()
    }

    /// Returns whether an event stamped with this connection identity is current.
    ///
    /// Callers must capture the instance identity when the backend event enters
    /// the AureaOS input pipeline, then validate it immediately before dispatch.
    /// A reconnect with the same runtime device key invalidates the old identity.
    pub fn accepts_instance(&self, id: InputDeviceId, instance: DeviceInstanceId) -> bool {
        let Ok(state) = self.state.lock() else {
            return false;
        };
        state.instances.get(&id).copied() == Some(instance) && state.lifecycle.accepts(instance)
    }

    /// Captures the current connection identity and next sequence at backend ingress.
    ///
    /// The returned envelope must travel with the payload until dispatch. Never
    /// look up a fresh identity later to relabel an already queued event.
    pub fn stamp_event<T>(
        &self,
        id: InputDeviceId,
        frame: Option<u64>,
        payload: T,
    ) -> Option<InputEventEnvelope<T>> {
        let mut state = self.state.lock().ok()?;
        let instance = state.instances.get(&id).copied()?;
        if !state.lifecycle.accepts(instance) {
            return None;
        }
        let sequence = state.event_sequencers.get_mut(&id)?.next_sequence()?;
        Some(InputEventEnvelope::new(instance, sequence, frame, payload))
    }

    /// Accepts only current-generation events in strictly increasing sequence order.
    ///
    /// A delayed event from a disconnected/reconnected device, or an event
    /// delivered out of order, is rejected before it can mutate input state.
    pub fn accepts_event<T>(&self, id: InputDeviceId, event: &InputEventEnvelope<T>) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        let instance = event.device();
        if instance.key.device_id != id.0
            || state.instances.get(&id).copied() != Some(instance)
            || !state.lifecycle.accepts(instance)
        {
            return false;
        }

        if state
            .last_event_sequences
            .get(&id)
            .is_some_and(|last| event.sequence() <= *last)
        {
            return false;
        }

        state.last_event_sequences.insert(id, event.sequence());
        true
    }

    /// Returns the number of currently registered pointing devices.
    pub fn device_count(&self) -> usize {
        self.state
            .lock()
            .map(|state| state.devices.len())
            .unwrap_or_default()
    }
}

impl InputDeviceProvider for PointingDeviceService {
    fn devices(&self) -> Vec<InputDeviceDescriptor> {
        self.state
            .lock()
            .map(|state| state.devices.values().cloned().collect())
            .unwrap_or_default()
    }

    fn device(&self, id: InputDeviceId) -> Option<InputDeviceDescriptor> {
        self.state
            .lock()
            .ok()
            .and_then(|state| state.devices.get(&id).cloned())
    }

    fn touchpad_report(&self, id: InputDeviceId) -> Option<TouchpadApplyReport> {
        PointingDeviceService::touchpad_report(self, id)
    }

    fn subscribe(&self) -> Receiver<InputDeviceEvent> {
        let (sender, receiver) = mpsc::channel();
        if let Ok(mut state) = self.state.lock() {
            state.subscribers.push(sender);
        }
        receiver
    }

    fn snapshot_and_subscribe(&self) -> (Vec<InputDeviceDescriptor>, Receiver<InputDeviceEvent>) {
        let (sender, receiver) = mpsc::channel();
        let Ok(mut state) = self.state.lock() else {
            return (Vec::new(), receiver);
        };
        let devices = state.devices.values().cloned().collect();
        state.subscribers.push(sender);
        (devices, receiver)
    }
}

fn is_pointing_device(kind: InputDeviceKind) -> bool {
    matches!(
        kind,
        InputDeviceKind::Mouse
            | InputDeviceKind::Touchpad
            | InputDeviceKind::Tablet
            | InputDeviceKind::TabletPad
            | InputDeviceKind::Touchscreen
    )
}

fn publish(state: &mut RegistryState, event: InputDeviceEvent) {
    state
        .subscribers
        .retain(|subscriber| subscriber.send(event.clone()).is_ok());
}

#[cfg(test)]
#[path = "../../aurea-compositor/tests/unit/input/pointing/registry_tests.rs"]
mod tests;
