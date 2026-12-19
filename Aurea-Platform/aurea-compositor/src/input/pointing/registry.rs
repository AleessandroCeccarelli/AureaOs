// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Multi-device inventory and lifecycle notifications for pointing hardware.

use std::{
    collections::HashMap,
    sync::{
        Mutex,
        mpsc::{self, Receiver, Sender},
    },
};

use aurea_desktop_api::input::{
    InputDeviceDescriptor, InputDeviceEvent, InputDeviceId, InputDeviceKind, InputDeviceProvider,
    StandardInputCapability, TouchpadApplyReport,
};

#[derive(Default)]
struct RegistryState {
    devices: HashMap<InputDeviceId, InputDeviceDescriptor>,
    touchpad_reports: HashMap<InputDeviceId, TouchpadApplyReport>,
    subscribers: Vec<Sender<InputDeviceEvent>>,
}

/// Coordinates the discovered pointing devices attached to one compositor seat.
///
/// The service deliberately stores device capabilities instead of assuming
/// that every device in a category supports the same features. Multiple
/// devices of the same or different kinds can be registered simultaneously.
#[derive(Default)]
pub struct PointingDeviceService {
    state: Mutex<RegistryState>,
}

impl PointingDeviceService {
    /// Creates an empty pointing-device service.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds or refreshes a discovered pointing device.
    ///
    /// Keyboard-only and composite devices are not classified as pointing
    /// devices by this service; their lifecycle belongs to other input
    /// services.
    pub(crate) fn connect(&self, descriptor: InputDeviceDescriptor) -> bool {
        if !is_pointing_device(descriptor.kind) {
            return false;
        }

        let Ok(mut state) = self.state.lock() else {
            return false;
        };

        let event = if state.devices.contains_key(&descriptor.id) {
            InputDeviceEvent::CapabilitiesChanged(descriptor.clone())
        } else {
            InputDeviceEvent::Connected(descriptor.clone())
        };
        // A device can be re-announced with changed capabilities or a changed
        // classification. Never expose a stale touchpad apply report as if it
        // described a device that is no longer a touchpad.
        if descriptor.kind != InputDeviceKind::Touchpad {
            state.touchpad_reports.remove(&descriptor.id);
        }
        state.devices.insert(descriptor.id, descriptor);
        publish(&mut state, event);
        true
    }

    /// Removes a device and notifies subscribers when it was registered.
    pub(crate) fn disconnect(&self, id: InputDeviceId) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return false;
        };

        state.touchpad_reports.remove(&id);
        if state.devices.remove(&id).is_none() {
            return false;
        }

        publish(&mut state, InputDeviceEvent::Disconnected(id));
        true
    }

    /// Adds capabilities only after the backend has observed the corresponding input.
    pub(crate) fn add_observed_capabilities(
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

    fn snapshot_and_subscribe(
        &self,
    ) -> (Vec<InputDeviceDescriptor>, Receiver<InputDeviceEvent>) {
        let (sender, receiver) = mpsc::channel();
        let Ok(mut state) = self.state.lock() else {
            return (Vec::new(), receiver);
        };
        // Snapshot and registration share the registry lock: every mutation
        // is therefore represented either in the snapshot or in the stream.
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
#[path = "../../../tests/unit/input/pointing/registry_tests.rs"]
mod tests;
