// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Input Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral aggregation of physical keyboards into one logical seat.

use std::collections::{HashMap, HashSet};

use aurea_desktop_api::input::{DeviceInstanceId, keyboard::PhysicalKeyIdentity};

/// Seat-local identity used for physical key ownership.
///
/// A known key uses its layout-independent HID physical identity. An unmapped
/// key receives a provider-opaque token scoped to one device generation; that
/// token is never interpreted as an evdev code and is never equated across devices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyboardSeatKey {
    Physical(PhysicalKeyIdentity),
    Unmapped {
        device: DeviceInstanceId,
        token: u64,
    },
}

impl KeyboardSeatKey {
    pub const fn physical(identity: PhysicalKeyIdentity) -> Self {
        Self::Physical(identity)
    }

    pub const fn unmapped(device: DeviceInstanceId, token: u64) -> Self {
        Self::Unmapped { device, token }
    }

    fn belongs_to(self, device: DeviceInstanceId) -> bool {
        match self {
            Self::Physical(_) => true,
            Self::Unmapped { device: owner, .. } => {
                owner.key.backend == device.key.backend
                    && owner.key.device_id == device.key.device_id
                    && owner.generation == device.generation
            }
        }
    }

    fn sort_key(self) -> (u8, u16, u16, Option<DeviceInstanceId>, u64) {
        match self {
            Self::Physical(identity) => (0, identity.usage_page, identity.usage, None, 0),
            Self::Unmapped { device, token } => (1, 0, 0, Some(device), token),
        }
    }
}

/// A logical transition after accounting for every physical keyboard on the seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardTransition {
    Pressed,
    Repeat,
    SuppressedPress,
    Released,
    SuppressedRelease,
    UnmatchedRelease,
    InvalidKeyScope,
}

/// Aggregates per-device key ownership into the single logical keyboard seat.
///
/// Device ownership is scoped to a connection generation. Known physical keys
/// aggregate across keyboards; unmapped tokens remain private to their source device.
#[derive(Debug, Default)]
struct KeyboardSeatState {
    pressed_by_device: HashMap<DeviceInstanceId, HashSet<KeyboardSeatKey>>,
}

impl KeyboardSeatState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies one ordered physical key transition.
    pub fn update(
        &mut self,
        device: DeviceInstanceId,
        key: KeyboardSeatKey,
        pressed: bool,
    ) -> KeyboardTransition {
        if !key.belongs_to(device) {
            return KeyboardTransition::InvalidKeyScope;
        }

        if pressed {
            if self
                .pressed_by_device
                .get(&device)
                .is_some_and(|keys| keys.contains(&key))
            {
                return KeyboardTransition::Repeat;
            }

            let held_by_seat = self.is_pressed(key);
            self.pressed_by_device
                .entry(device)
                .or_default()
                .insert(key);

            if held_by_seat {
                KeyboardTransition::SuppressedPress
            } else {
                KeyboardTransition::Pressed
            }
        } else {
            let Some(keys) = self.pressed_by_device.get_mut(&device) else {
                return KeyboardTransition::UnmatchedRelease;
            };
            if !keys.remove(&key) {
                return KeyboardTransition::UnmatchedRelease;
            }
            if keys.is_empty() {
                self.pressed_by_device.remove(&device);
            }

            if self.is_pressed(key) {
                KeyboardTransition::SuppressedRelease
            } else {
                KeyboardTransition::Released
            }
        }
    }

    /// Releases keys owned by a disconnected device.
    ///
    /// Only keys no longer held by another device are returned in deterministic order.
    pub fn remove_device(&mut self, device: DeviceInstanceId) -> Vec<KeyboardSeatKey> {
        let Some(removed) = self.pressed_by_device.remove(&device) else {
            return Vec::new();
        };
        let mut released = removed
            .into_iter()
            .filter(|key| !self.is_pressed(*key))
            .collect::<Vec<_>>();
        released.sort_by_key(|key| key.sort_key());
        released
    }

    /// Returns unique logical keys currently held, in deterministic order.
    pub fn pressed_keys(&self) -> Vec<KeyboardSeatKey> {
        let mut keys = self
            .pressed_by_device
            .values()
            .flat_map(|device_keys| device_keys.iter().copied())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        keys.sort_by_key(|key| key.sort_key());
        keys
    }

    /// Returns whether this physical device currently owns the key.
    pub fn owns_key(&self, device: DeviceInstanceId, key: KeyboardSeatKey) -> bool {
        key.belongs_to(device)
            && self
                .pressed_by_device
                .get(&device)
                .is_some_and(|keys| keys.contains(&key))
    }

    pub fn is_pressed(&self, key: KeyboardSeatKey) -> bool {
        self.pressed_by_device
            .values()
            .any(|keys| keys.contains(&key))
    }

    pub fn pressed_for_device(&self, device: DeviceInstanceId) -> Vec<KeyboardSeatKey> {
        let mut keys = self
            .pressed_by_device
            .get(&device)
            .map(|keys| keys.iter().copied().collect::<Vec<_>>())
            .unwrap_or_default();
        keys.sort_by_key(|key| key.sort_key());
        keys
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_desktop_api::input::{BackendInstanceId, DeviceRuntimeKey};

    fn device(id: u64, generation: u64) -> DeviceInstanceId {
        DeviceInstanceId::new(DeviceRuntimeKey::new(BackendInstanceId(1), id), generation)
    }

    fn key(usage: u16) -> KeyboardSeatKey {
        KeyboardSeatKey::physical(PhysicalKeyIdentity::new(0x07, usage).unwrap())
    }

    #[test]
    fn two_keyboards_share_one_logical_physical_key_state() {
        let mut seat = KeyboardSeatState::new();
        let first = device(1, 1);
        let second = device(2, 1);
        let key = key(0x04);

        assert_eq!(seat.update(first, key, true), KeyboardTransition::Pressed);
        assert_eq!(
            seat.update(second, key, true),
            KeyboardTransition::SuppressedPress
        );
        assert_eq!(
            seat.update(first, key, false),
            KeyboardTransition::SuppressedRelease
        );
        assert!(seat.is_pressed(key));
        assert_eq!(
            seat.update(second, key, false),
            KeyboardTransition::Released
        );
        assert!(!seat.is_pressed(key));
    }

    #[test]
    fn repeat_is_distinct_from_another_devices_press() {
        let mut seat = KeyboardSeatState::new();
        let device = device(7, 1);
        let key = key(0x04);
        assert_eq!(seat.update(device, key, true), KeyboardTransition::Pressed);
        assert_eq!(seat.update(device, key, true), KeyboardTransition::Repeat);
        assert_eq!(
            seat.update(device, key, false),
            KeyboardTransition::Released
        );
    }

    #[test]
    fn disconnect_releases_only_keys_without_another_owner() {
        let mut seat = KeyboardSeatState::new();
        let first = device(1, 1);
        let second = device(2, 1);
        let a = key(0x04);
        let b = key(0x05);
        seat.update(first, a, true);
        seat.update(first, b, true);
        seat.update(second, b, true);

        assert_eq!(seat.remove_device(first), vec![a]);
        assert!(seat.is_pressed(b));
        assert_eq!(seat.remove_device(second), vec![b]);
        assert!(!seat.is_pressed(b));
    }

    #[test]
    fn snapshots_are_unique_sorted_and_scoped_per_device() {
        let mut seat = KeyboardSeatState::new();
        let first = device(11, 1);
        let second = device(12, 1);
        let a = key(0x04);
        let b = key(0x05);
        let c = key(0x06);

        seat.update(first, b, true);
        seat.update(first, a, true);
        seat.update(second, b, true);
        seat.update(second, c, true);

        assert_eq!(seat.pressed_keys(), vec![a, b, c]);
        assert_eq!(seat.pressed_for_device(first), vec![a, b]);
        assert_eq!(seat.pressed_for_device(second), vec![b, c]);
    }

    #[test]
    fn unmapped_tokens_are_scoped_to_their_device() {
        let mut seat = KeyboardSeatState::new();
        let first = device(1, 1);
        let second = device(2, 1);
        let first_unknown = KeyboardSeatKey::unmapped(first, 9);
        let second_unknown = KeyboardSeatKey::unmapped(second, 9);

        assert_eq!(
            seat.update(first, first_unknown, true),
            KeyboardTransition::Pressed
        );
        assert_eq!(
            seat.update(second, second_unknown, true),
            KeyboardTransition::Pressed
        );
        assert_eq!(seat.pressed_keys().len(), 2);
        assert_eq!(
            seat.update(first, first_unknown, false),
            KeyboardTransition::Released
        );
        assert!(seat.is_pressed(second_unknown));
    }

    #[test]
    fn unmapped_token_from_another_device_is_rejected() {
        let mut seat = KeyboardSeatState::new();
        let first = device(1, 1);
        let second = device(2, 1);
        let foreign_key = KeyboardSeatKey::unmapped(first, 44);

        assert_eq!(
            seat.update(second, foreign_key, true),
            KeyboardTransition::InvalidKeyScope
        );
        assert!(seat.pressed_keys().is_empty());
    }

    #[test]
    fn old_connection_generation_cannot_release_replacement_ownership() {
        let mut seat = KeyboardSeatState::new();
        let old = device(77, 1);
        let current = device(77, 2);
        let key = key(0x04);

        assert_eq!(seat.update(old, key, true), KeyboardTransition::Pressed);
        assert_eq!(seat.remove_device(old), vec![key]);
        assert_eq!(seat.update(current, key, true), KeyboardTransition::Pressed);
        assert_eq!(
            seat.update(old, key, false),
            KeyboardTransition::UnmatchedRelease
        );
        assert!(seat.owns_key(current, key));
        assert_eq!(
            seat.update(current, key, false),
            KeyboardTransition::Released
        );
    }

    #[test]
    fn unmatched_release_does_not_change_seat_state() {
        let mut seat = KeyboardSeatState::new();
        assert_eq!(
            seat.update(device(1, 1), key(0x04), false),
            KeyboardTransition::UnmatchedRelease
        );
        assert!(seat.pressed_keys().is_empty());
    }
}

/// Owns the single hardware-neutral logical keyboard seat state.
///
/// Platform adapters may coordinate transitions through this manager, but do
/// not own or mirror the underlying key ownership registry.
#[derive(Debug, Default)]
pub struct KeyboardSeatManager {
    state: KeyboardSeatState,
}

impl KeyboardSeatManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(
        &mut self,
        device: DeviceInstanceId,
        key: KeyboardSeatKey,
        pressed: bool,
    ) -> KeyboardTransition {
        self.state.update(device, key, pressed)
    }

    pub fn remove_device(&mut self, device: DeviceInstanceId) -> Vec<KeyboardSeatKey> {
        self.state.remove_device(device)
    }

    pub fn pressed_keys(&self) -> Vec<KeyboardSeatKey> {
        self.state.pressed_keys()
    }

    pub fn owns_key(&self, device: DeviceInstanceId, key: KeyboardSeatKey) -> bool {
        self.state.owns_key(device, key)
    }

    pub fn is_pressed(&self, key: KeyboardSeatKey) -> bool {
        self.state.is_pressed(key)
    }

    pub fn pressed_for_device(&self, device: DeviceInstanceId) -> Vec<KeyboardSeatKey> {
        self.state.pressed_for_device(device)
    }
}
