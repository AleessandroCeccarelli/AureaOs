// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Inventory of physical tablet and tablet-pad devices.

use std::collections::HashMap;

use aurea_desktop_api::input::{InputDeviceDescriptor, InputDeviceId};

/// Tracks physical devices independently from protocol resources and tools.
#[derive(Debug, Default)]
pub(crate) struct TabletDeviceRegistry {
    devices: HashMap<InputDeviceId, InputDeviceDescriptor>,
}

impl TabletDeviceRegistry {
    pub(crate) fn register(&mut self, descriptor: InputDeviceDescriptor) -> bool {
        let id = descriptor.id;
        self.devices.insert(id, descriptor).is_none()
    }

    pub(crate) fn descriptor(&self, device: InputDeviceId) -> Option<&InputDeviceDescriptor> {
        self.devices.get(&device)
    }

    pub(crate) fn remove(&mut self, device: InputDeviceId) -> bool {
        self.devices.remove(&device).is_some()
    }

    pub(crate) fn contains(&self, device: InputDeviceId) -> bool {
        self.devices.contains_key(&device)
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
    use aurea_desktop_api::input::{InputDeviceCapabilities, InputDeviceKind};

    fn descriptor(id: InputDeviceId) -> InputDeviceDescriptor {
        InputDeviceDescriptor {
            id,
            kind: InputDeviceKind::Tablet,
            name: format!("Tablet {}", id.0),
            vendor_id: None,
            product_id: None,
            persistent_id: None,
            tablet_model: None,
            capabilities: InputDeviceCapabilities::default(),
        }
    }

    #[test]
    fn physical_device_registration_is_idempotent() {
        let device = InputDeviceId(41);
        let mut registry = TabletDeviceRegistry::default();
        assert!(registry.register(descriptor(device)));
        assert!(!registry.register(descriptor(device)));
        assert!(registry.contains(device));
        assert_eq!(registry.len(), 1);
    }

    #[test]
    fn removing_device_does_not_affect_other_devices() {
        let first = InputDeviceId(41);
        let second = InputDeviceId(42);
        let mut registry = TabletDeviceRegistry::default();
        registry.register(descriptor(first));
        registry.register(descriptor(second));
        assert!(registry.remove(first));
        assert!(!registry.contains(first));
        assert!(registry.contains(second));
        assert_eq!(registry.len(), 1);
    }

    #[test]
    fn registry_retains_the_latest_physical_descriptor() {
        let device = InputDeviceId(43);
        let mut registry = TabletDeviceRegistry::default();
        let mut first = descriptor(device);
        first.name = "Tablet initial".to_string();
        assert!(registry.register(first));
        let mut updated = descriptor(device);
        updated.name = "Tablet refreshed".to_string();
        assert!(!registry.register(updated));
        assert_eq!(
            registry.descriptor(device).map(|value| value.name.as_str()),
            Some("Tablet refreshed")
        );
    }
}
