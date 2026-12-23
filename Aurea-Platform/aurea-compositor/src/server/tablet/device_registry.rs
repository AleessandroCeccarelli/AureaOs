// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Inventory of physical tablet and tablet-pad devices.

use std::collections::HashSet;

use aurea_desktop_api::input::InputDeviceId;

/// Tracks physical devices independently from protocol resources and tools.
#[derive(Debug, Default)]
pub(crate) struct TabletDeviceRegistry {
    devices: HashSet<InputDeviceId>,
}

impl TabletDeviceRegistry {
    pub(crate) fn register(&mut self, device: InputDeviceId) -> bool {
        self.devices.insert(device)
    }

    pub(crate) fn remove(&mut self, device: InputDeviceId) -> bool {
        self.devices.remove(&device)
    }

    pub(crate) fn contains(&self, device: InputDeviceId) -> bool {
        self.devices.contains(&device)
    }

    pub(crate) fn len(&self) -> usize {
        self.devices.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.devices.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_device_registration_is_idempotent() {
        let device = InputDeviceId(41);
        let mut registry = TabletDeviceRegistry::default();
        assert!(registry.register(device));
        assert!(!registry.register(device));
        assert!(registry.contains(device));
        assert_eq!(registry.len(), 1);
    }

    #[test]
    fn removing_device_does_not_affect_other_devices() {
        let first = InputDeviceId(41);
        let second = InputDeviceId(42);
        let mut registry = TabletDeviceRegistry::default();
        registry.register(first);
        registry.register(second);
        assert!(registry.remove(first));
        assert!(!registry.contains(first));
        assert!(registry.contains(second));
        assert_eq!(registry.len(), 1);
    }
}
