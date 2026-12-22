// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Connection-generation tracking for native input devices.

use std::collections::HashMap;

use aurea_desktop_api::input::{
    DeviceInstanceId, DeviceRuntimeKey, InputEventEnvelope, InputEventSequence,
};

/// Tracks the active connection generation for each runtime device key.
///
/// A reconnect always receives a new generation. Queued events carrying an
/// older instance can therefore be rejected without consulting libinput or
/// compositor-specific state.
#[derive(Debug, Default)]
pub struct DeviceGenerationTracker {
    generations: HashMap<DeviceRuntimeKey, u64>,
    active: HashMap<DeviceRuntimeKey, DeviceInstanceId>,
    sequences: HashMap<DeviceInstanceId, u64>,
}

impl DeviceGenerationTracker {
    /// Marks a device connected and returns its current connection identity.
    ///
    /// Duplicate add notifications are idempotent while the same runtime key
    /// is active. After removal, the next connection advances the generation.
    pub fn connect(&mut self, key: DeviceRuntimeKey) -> DeviceInstanceId {
        if let Some(instance) = self.active.get(&key) {
            return *instance;
        }

        let generation = self
            .generations
            .get(&key)
            .copied()
            .unwrap_or(0)
            .checked_add(1)
            .expect("input device connection generation exhausted");
        let instance = DeviceInstanceId::new(key, generation);
        self.generations.insert(key, generation);
        self.active.insert(key, instance);
        self.sequences.insert(instance, 0);
        instance
    }

    /// Retires the active connection and returns the identity being removed.
    ///
    /// Unknown or already removed devices return no identity; their generation
    /// history remains so a later reconnect cannot reuse an old identity.
    pub fn disconnect(&mut self, key: DeviceRuntimeKey) -> Option<DeviceInstanceId> {
        let retired = self.active.remove(&key);
        if let Some(instance) = retired {
            self.sequences.remove(&instance);
        }
        retired
    }

    /// Returns true only while this exact connection generation is active.
    pub fn accepts(&self, instance: DeviceInstanceId) -> bool {
        self.active.get(&instance.key) == Some(&instance)
    }

    /// Returns the active identity for a runtime key, if connected.
    pub fn current(&self, key: DeviceRuntimeKey) -> Option<DeviceInstanceId> {
        self.active.get(&key).copied()
    }

    /// Creates an ingress envelope for the active connection and assigns
    /// its next per-generation sequence number.
    ///
    /// Sequence numbering restarts at one after reconnect. A stale connection
    /// cannot mint envelopes because its sequence state is retired on removal.
    pub fn envelope<T>(
        &mut self,
        instance: DeviceInstanceId,
        frame: Option<u64>,
        payload: T,
    ) -> Option<InputEventEnvelope<T>> {
        if !self.accepts(instance) {
            return None;
        }

        let sequence = self.sequences.get_mut(&instance)?;
        *sequence = sequence
            .checked_add(1)
            .expect("input event sequence exhausted");
        Some(InputEventEnvelope::new(
            instance,
            InputEventSequence(*sequence),
            frame,
            payload,
        ))
    }

    /// Number of currently connected runtime devices.
    pub fn active_count(&self) -> usize {
        self.active.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_desktop_api::input::BackendInstanceId;

    fn key(device_id: u64) -> DeviceRuntimeKey {
        DeviceRuntimeKey::new(BackendInstanceId(7), device_id)
    }

    #[test]
    fn duplicate_connect_is_idempotent() {
        let mut tracker = DeviceGenerationTracker::default();
        let first = tracker.connect(key(12));

        assert_eq!(tracker.connect(key(12)), first);
        assert_eq!(tracker.active_count(), 1);
    }

    #[test]
    fn reconnect_advances_generation_and_rejects_stale_events() {
        let mut tracker = DeviceGenerationTracker::default();
        let first = tracker.connect(key(12));

        assert_eq!(tracker.disconnect(key(12)), Some(first));
        assert!(!tracker.accepts(first));

        let second = tracker.connect(key(12));
        assert_eq!(second.generation, first.generation + 1);
        assert!(!tracker.accepts(first));
        assert!(tracker.accepts(second));
    }

    #[test]
    fn envelopes_are_sequenced_and_stale_generations_are_rejected() {
        let mut tracker = DeviceGenerationTracker::default();
        let first = tracker.connect(key(12));

        let one = tracker.envelope(first, Some(1), "first").unwrap();
        let two = tracker.envelope(first, Some(1), "second").unwrap();
        assert_eq!(one.sequence(), InputEventSequence(1));
        assert_eq!(two.sequence(), InputEventSequence(2));
        assert_eq!(one.frame(), Some(1));

        tracker.disconnect(key(12));
        assert!(tracker.envelope(first, None, "stale").is_none());

        let second = tracker.connect(key(12));
        let fresh = tracker.envelope(second, None, "fresh").unwrap();
        assert_eq!(fresh.sequence(), InputEventSequence(1));
    }

    #[test]
    fn unknown_disconnect_does_not_create_or_advance_identity() {
        let mut tracker = DeviceGenerationTracker::default();
        assert_eq!(tracker.disconnect(key(44)), None);

        let connected = tracker.connect(key(44));
        assert_eq!(connected.generation, 1);
    }

    #[test]
    fn device_generations_are_isolated_by_runtime_key() {
        let mut tracker = DeviceGenerationTracker::default();
        let first = tracker.connect(key(1));
        let other = tracker.connect(key(2));

        assert_eq!(first.generation, 1);
        assert_eq!(other.generation, 1);
        assert_ne!(first.key, other.key);
        assert!(tracker.accepts(first));
        assert!(tracker.accepts(other));
    }
}
