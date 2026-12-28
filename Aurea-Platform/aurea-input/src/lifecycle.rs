// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Input Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Generation-aware device connection lifecycle.

use std::collections::HashMap;

use aurea_desktop_api::input::{DeviceInstanceId, DeviceRuntimeKey};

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
    GenerationExhausted,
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
        let Some(next_generation) = generation.checked_add(1) else {
            // Do not wrap or saturate: either would allow an old queued event
            // to become indistinguishable from a future connection.
            if let Some(previous) = previous {
                self.active.insert(key, previous);
            }
            return DeviceLifecycleTransition::GenerationExhausted;
        };
        *generation = next_generation;
        let current = DeviceInstanceId::new(key, next_generation);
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
#[path = "../tests/unit/lifecycle_tests.rs"]
mod tests;
