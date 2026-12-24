// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Provider-owned registry for live libinput device handles.
//!
//! The registry stays on the Calloop thread: libinput device handles are not
//! required to be Send or Sync. Compositor code can request a scoped operation
//! but cannot retain a raw handle in its runtime state.

use aurea_desktop_api::input::InputDeviceId;
use input::Device;
use std::collections::HashMap;

/// Owns the live native handles for one Linux input backend instance.
#[derive(Default)]
pub struct LinuxInputDeviceRegistry {
    devices: HashMap<InputDeviceId, Device>,
}

impl LinuxInputDeviceRegistry {
    /// Creates an empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes ownership of a newly connected device handle.
    /// Returns a previous handle if the ID was already registered.
    pub fn insert(&mut self, id: InputDeviceId, device: Device) -> Option<Device> {
        self.devices.insert(id, device)
    }

    /// Retires a device and returns its handle to the provider lifecycle path.
    pub fn remove(&mut self, id: InputDeviceId) -> Option<Device> {
        self.devices.remove(&id)
    }

    /// Runs a short provider operation without transferring handle ownership.
    pub fn with_device_mut<R>(
        &mut self,
        id: InputDeviceId,
        operation: impl FnOnce(&mut Device) -> R,
    ) -> Option<R> {
        self.devices.get_mut(&id).map(operation)
    }

    /// Applies a touchpad profile through the provider without exposing its handle.
    pub fn configure_touchpad(
        &mut self,
        id: InputDeviceId,
        settings: aurea_desktop_api::input::TouchpadSettings,
    ) -> Option<aurea_desktop_api::input::TouchpadApplyReport> {
        self.with_device_mut(id, |device| {
            crate::touchpad_settings::apply(device, settings)
        })
        .flatten()
    }

    /// Applies a mouse acceleration profile through the provider.
    pub fn configure_pointer(
        &mut self,
        id: InputDeviceId,
        settings: aurea_desktop_api::input::pointer::PointerSettings,
    ) -> bool {
        self.with_device_mut(id, |device| {
            crate::pointer_acceleration::configure_pointer_acceleration(device, settings);
        })
        .is_some()
    }

    /// Reports whether a live device handle is registered.
    pub fn contains(&self, id: InputDeviceId) -> bool {
        self.devices.contains_key(&id)
    }

    /// Returns the IDs of all currently registered handles.
    pub fn device_ids(&self) -> Vec<InputDeviceId> {
        self.devices.keys().copied().collect()
    }

    /// Drops every retained handle during backend/session teardown.
    pub fn clear(&mut self) {
        self.devices.clear();
    }

    /// Number of live handles owned by this registry.
    pub fn len(&self) -> usize {
        self.devices.len()
    }

    /// Whether this registry owns no live handles.
    pub fn is_empty(&self) -> bool {
        self.devices.is_empty()
    }
}
