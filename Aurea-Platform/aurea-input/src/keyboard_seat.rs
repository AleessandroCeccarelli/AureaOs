// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Input Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral aggregation of physical keyboards into one logical seat.

use std::collections::{HashMap, HashSet};

use aurea_desktop_api::input::DeviceInstanceId;

/// A logical transition after accounting for every physical keyboard on the seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardTransition {
    /// The key became logically pressed for the first time.
    Pressed,
    /// The same physical keyboard repeated a press for an already-held key.
    Repeat,
    /// Another keyboard already held this key; no second seat press is emitted.
    SuppressedPress,
    /// The key became logically released after its final physical holder released it.
    Released,
    /// This device released the key, but another keyboard still holds it.
    SuppressedRelease,
    /// The device did not own this pressed key; the release is stale or unmatched.
    UnmatchedRelease,
}

/// Aggregates per-device key ownership into the single logical Wayland seat.
///
/// This service deliberately knows nothing about evdev, XKB or Wayland protocol objects.
/// Device ownership is scoped to a connection generation, so stale events from a
/// disconnected instance cannot mutate the state of a replacement connection.
/// Key codes remain opaque provider values at this transitional boundary.
/// XKB interpretation remains in the platform adapter until it is moved here
/// behind a platform-neutral event contract.
#[derive(Debug, Default)]
pub struct KeyboardSeatState {
    pressed_by_device: HashMap<DeviceInstanceId, HashSet<u32>>,
}

impl KeyboardSeatState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies one ordered physical key transition.
    pub fn update(
        &mut self,
        device: DeviceInstanceId,
        keycode: u32,
        pressed: bool,
    ) -> KeyboardTransition {
        if pressed {
            let already_owned = self
                .pressed_by_device
                .get(&device)
                .is_some_and(|keys| keys.contains(&keycode));
            if already_owned {
                return KeyboardTransition::Repeat;
            }

            let held_by_seat = self
                .pressed_by_device
                .values()
                .any(|keys| keys.contains(&keycode));
            self.pressed_by_device
                .entry(device)
                .or_default()
                .insert(keycode);

            if held_by_seat {
                KeyboardTransition::SuppressedPress
            } else {
                KeyboardTransition::Pressed
            }
        } else {
            let Some(keys) = self.pressed_by_device.get_mut(&device) else {
                return KeyboardTransition::UnmatchedRelease;
            };
            if !keys.remove(&keycode) {
                return KeyboardTransition::UnmatchedRelease;
            }
            if keys.is_empty() {
                self.pressed_by_device.remove(&device);
            }

            if self
                .pressed_by_device
                .values()
                .any(|keys| keys.contains(&keycode))
            {
                KeyboardTransition::SuppressedRelease
            } else {
                KeyboardTransition::Released
            }
        }
    }

    /// Releases keys owned by a disconnected device.
    ///
    /// Only keys no longer held by any other device are returned, sorted for
    /// deterministic protocol delivery and tests.
    pub fn remove_device(&mut self, device: DeviceInstanceId) -> Vec<u32> {
        let Some(removed) = self.pressed_by_device.remove(&device) else {
            return Vec::new();
        };
        let mut released = removed
            .into_iter()
            .filter(|keycode| {
                !self
                    .pressed_by_device
                    .values()
                    .any(|keys| keys.contains(keycode))
            })
            .collect::<Vec<_>>();
        released.sort_unstable();
        released
    }

    /// Returns all currently held logical seat keys in deterministic order.
    pub fn pressed_keys(&self) -> Vec<u32> {
        let mut keys = self
            .pressed_by_device
            .values()
            .flat_map(|device_keys| device_keys.iter().copied())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        keys.sort_unstable();
        keys
    }

    /// Returns whether this physical device currently owns the key.
    ///
    /// This is distinct from logical seat state: another keyboard may also
    /// hold the same key while this device remains an owner.
    pub fn owns_key(&self, device: DeviceInstanceId, keycode: u32) -> bool {
        self.pressed_by_device
            .get(&device)
            .is_some_and(|keys| keys.contains(&keycode))
    }

    pub fn is_pressed(&self, keycode: u32) -> bool {
        self.pressed_by_device
            .values()
            .any(|keys| keys.contains(&keycode))
    }

    pub fn pressed_for_device(&self, device: DeviceInstanceId) -> Vec<u32> {
        let mut keys = self
            .pressed_by_device
            .get(&device)
            .map(|keys| keys.iter().copied().collect::<Vec<_>>())
            .unwrap_or_default();
        keys.sort_unstable();
        keys
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_desktop_api::input::{BackendInstanceId, DeviceRuntimeKey};

    fn device(id: u64) -> DeviceInstanceId {
        DeviceInstanceId::new(DeviceRuntimeKey::new(BackendInstanceId(1), id), 1)
    }

    #[test]
    fn two_keyboards_share_one_logical_key_state() {
        let mut seat = KeyboardSeatState::new();
        let first = device(1);
        let second = device(2);

        assert_eq!(seat.update(first, 30, true), KeyboardTransition::Pressed);
        assert_eq!(
            seat.update(second, 30, true),
            KeyboardTransition::SuppressedPress
        );
        assert_eq!(
            seat.update(first, 30, false),
            KeyboardTransition::SuppressedRelease
        );
        assert!(seat.is_pressed(30));
        assert_eq!(seat.update(second, 30, false), KeyboardTransition::Released);
        assert!(!seat.is_pressed(30));
    }

    #[test]
    fn repeated_press_is_distinct_from_another_devices_press() {
        let mut seat = KeyboardSeatState::new();
        let device = device(7);
        assert_eq!(seat.update(device, 42, true), KeyboardTransition::Pressed);
        assert_eq!(seat.update(device, 42, true), KeyboardTransition::Repeat);
        assert_eq!(seat.update(device, 42, false), KeyboardTransition::Released);
    }

    #[test]
    fn repeated_press_on_one_keyboard_does_not_duplicate_another_devices_ownership() {
        let mut seat = KeyboardSeatState::new();
        let first = device(21);
        let second = device(22);

        assert_eq!(seat.update(first, 42, true), KeyboardTransition::Pressed);
        assert_eq!(
            seat.update(second, 42, true),
            KeyboardTransition::SuppressedPress
        );
        assert_eq!(seat.update(second, 42, true), KeyboardTransition::Repeat);

        // Removing the first owner must not release a key still held by the second.
        assert_eq!(seat.remove_device(first), Vec::<u32>::new());
        assert!(seat.is_pressed(42));
        assert_eq!(seat.pressed_for_device(second), vec![42]);
        assert_eq!(seat.update(second, 42, false), KeyboardTransition::Released);
        assert!(!seat.is_pressed(42));
    }

    #[test]
    fn disconnect_releases_only_keys_without_another_owner() {
        let mut seat = KeyboardSeatState::new();
        let first = device(1);
        let second = device(2);
        seat.update(first, 10, true);
        seat.update(first, 20, true);
        seat.update(second, 20, true);

        assert_eq!(seat.remove_device(first), vec![10]);
        assert!(seat.is_pressed(20));
        assert_eq!(seat.remove_device(second), vec![20]);
        assert!(!seat.is_pressed(20));
    }

    #[test]
    fn held_key_snapshots_are_unique_sorted_and_scoped_per_device() {
        let mut seat = KeyboardSeatState::new();
        let first = device(11);
        let second = device(12);

        seat.update(first, 42, true);
        seat.update(first, 30, true);
        seat.update(second, 42, true);
        seat.update(second, 20, true);

        assert_eq!(seat.pressed_keys(), vec![20, 30, 42]);
        assert_eq!(seat.pressed_for_device(first), vec![30, 42]);
        assert_eq!(seat.pressed_for_device(second), vec![20, 42]);

        seat.update(first, 30, false);
        assert_eq!(seat.pressed_keys(), vec![20, 42]);
        assert_eq!(seat.pressed_for_device(first), vec![42]);
    }

    #[test]
    fn repeat_and_disconnect_preserve_the_remaining_keyboard_owner() {
        let mut seat = KeyboardSeatState::new();
        let first = device(41);
        let second = device(42);

        assert_eq!(seat.update(first, 29, true), KeyboardTransition::Pressed);
        assert_eq!(
            seat.update(second, 29, true),
            KeyboardTransition::SuppressedPress
        );
        assert_eq!(seat.update(second, 29, true), KeyboardTransition::Repeat);
        assert_eq!(
            seat.update(first, 29, false),
            KeyboardTransition::SuppressedRelease
        );

        // A repeat is not a new ownership claim; disconnecting the second
        // keyboard must release exactly one final logical key transition.
        assert_eq!(seat.remove_device(second), vec![29]);
        assert!(seat.pressed_keys().is_empty());
        assert_eq!(
            seat.update(first, 29, false),
            KeyboardTransition::UnmatchedRelease
        );
    }

    #[test]
    fn reconnect_after_disconnect_starts_with_clean_key_ownership() {
        let mut seat = KeyboardSeatState::new();
        let device = device(31);

        assert_eq!(seat.update(device, 30, true), KeyboardTransition::Pressed);
        assert_eq!(seat.remove_device(device), vec![30]);
        assert!(!seat.is_pressed(30));

        // The same runtime device ID may be reused after a new connection
        // generation; its old pressed-key ownership must not survive.
        assert_eq!(
            seat.update(device, 30, false),
            KeyboardTransition::UnmatchedRelease
        );
        assert_eq!(seat.update(device, 30, true), KeyboardTransition::Pressed);
        assert_eq!(seat.pressed_for_device(device), vec![30]);
        assert_eq!(seat.update(device, 30, false), KeyboardTransition::Released);
    }

    #[test]
    fn physical_key_ownership_is_scoped_to_its_device() {
        let mut seat = KeyboardSeatState::new();
        let first = device(51);
        let second = device(52);

        assert!(!seat.owns_key(first, 30));
        seat.update(first, 30, true);
        seat.update(second, 30, true);
        assert!(seat.owns_key(first, 30));
        assert!(seat.owns_key(second, 30));
        seat.update(first, 30, false);
        assert!(!seat.owns_key(first, 30));
        assert!(seat.owns_key(second, 30));
    }

    #[test]
    fn unmatched_release_does_not_change_seat_state() {
        let mut seat = KeyboardSeatState::new();
        assert_eq!(
            seat.update(device(1), 99, false),
            KeyboardTransition::UnmatchedRelease
        );
        assert!(!seat.is_pressed(99));
    }
    #[test]
    fn old_connection_generation_cannot_release_replacement_ownership() {
        let mut seat = KeyboardSeatState::new();
        let old = DeviceInstanceId::new(
            DeviceRuntimeKey::new(BackendInstanceId(1), 77),
            1,
        );
        let current = DeviceInstanceId::new(
            DeviceRuntimeKey::new(BackendInstanceId(1), 77),
            2,
        );

        assert_eq!(seat.update(old, 30, true), KeyboardTransition::Pressed);
        assert_eq!(seat.remove_device(old), vec![30]);
        assert_eq!(seat.update(current, 30, true), KeyboardTransition::Pressed);

        // A delayed release from generation 1 is unmatched and cannot clear generation 2.
        assert_eq!(
            seat.update(old, 30, false),
            KeyboardTransition::UnmatchedRelease
        );
        assert!(seat.owns_key(current, 30));
        assert_eq!(seat.update(current, 30, false), KeyboardTransition::Released);
    }

}
