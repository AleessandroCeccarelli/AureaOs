// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Input Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Generation-aware device connection lifecycle.

use std::collections::HashMap;

use crate::identity::{DeviceInstanceId, DeviceRuntimeKey};

/// Lifecycle transition returned by the registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceLifecycleTransition {
    Connected(DeviceInstanceId),
    Reconnected {
        previous: DeviceInstanceId,
        current: DeviceInstanceId,
    },
    Disconnected(DeviceInstanceId),
    UnknownDevice,
}

/// Tracks active device generations and rejects events from stale instances.
#[derive(Debug, Default)]
pub struct DeviceLifecycleManager {
    generations: HashMap<DeviceRuntimeKey, u64>,
    active: HashMap<DeviceRuntimeKey, DeviceInstanceId>,
}

impl DeviceLifecycleManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts a device instance. Reusing an active key first retires the old
    /// generation, then returns a new generation for the replacement.
    pub fn connect(&mut self, key: DeviceRuntimeKey) -> DeviceLifecycleTransition {
        let previous = self.active.remove(&key);
        let generation = self.generations.entry(key).or_insert(0);
        *generation = generation.saturating_add(1);
        let current = DeviceInstanceId::new(key, *generation);
        self.active.insert(key, current);

        match previous {
            Some(previous) => DeviceLifecycleTransition::Reconnected { previous, current },
            None => DeviceLifecycleTransition::Connected(current),
        }
    }

    /// Disconnects only the currently active generation.
    pub fn disconnect(&mut self, instance: DeviceInstanceId) -> DeviceLifecycleTransition {
        if self.active.get(&instance.key).copied() != Some(instance) {
            return DeviceLifecycleTransition::UnknownDevice;
        }
        self.active.remove(&instance.key);
        DeviceLifecycleTransition::Disconnected(instance)
    }

    /// Returns true only for the currently active connection generation.
    pub fn accepts(&self, instance: DeviceInstanceId) -> bool {
        self.active.get(&instance.key).copied() == Some(instance)
    }

    pub fn active_instance(&self, key: DeviceRuntimeKey) -> Option<DeviceInstanceId> {
        self.active.get(&key).copied()
    }

    pub fn active_count(&self) -> usize {
        self.active.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::BackendInstanceId;

    fn key() -> DeviceRuntimeKey {
        DeviceRuntimeKey::new(BackendInstanceId(7), 12)
    }

    #[test]
    fn accepts_only_current_generation() {
        let mut manager = DeviceLifecycleManager::new();
        let DeviceLifecycleTransition::Connected(first) = manager.connect(key()) else {
            panic!("expected initial connection");
        };
        assert!(manager.accepts(first));

        let DeviceLifecycleTransition::Reconnected { previous, current } = manager.connect(key()) else {
            panic!("expected replacement connection");
        };
        assert_eq!(previous, first);
        assert!(!manager.accepts(first));
        assert!(manager.accepts(current));
    }

    #[test]
    fn stale_disconnect_cannot_remove_reconnected_device() {
        let mut manager = DeviceLifecycleManager::new();
        let DeviceLifecycleTransition::Connected(first) = manager.connect(key()) else {
            panic!("expected initial connection");
        };
        let DeviceLifecycleTransition::Reconnected { current, .. } = manager.connect(key()) else {
            panic!("expected replacement connection");
        };

        assert_eq!(manager.disconnect(first), DeviceLifecycleTransition::UnknownDevice);
        assert!(manager.accepts(current));
        assert_eq!(manager.active_count(), 1);
    }

    #[test]
    fn disconnect_is_idempotently_rejected_after_first_removal() {
        let mut manager = DeviceLifecycleManager::new();
        let DeviceLifecycleTransition::Connected(instance) = manager.connect(key()) else {
            panic!("expected connection");
        };
        assert_eq!(manager.disconnect(instance), DeviceLifecycleTransition::Disconnected(instance));
        assert_eq!(manager.disconnect(instance), DeviceLifecycleTransition::UnknownDevice);
        assert_eq!(manager.active_count(), 0);
    }
}
