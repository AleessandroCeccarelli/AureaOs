// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resolves Linux keyboard transitions into neutral seat-key identities.

use std::collections::HashMap;

use aurea_desktop_api::input::DeviceInstanceId;
use aurea_input::KeyboardSeatKey;

use crate::physical_key_identity_from_evdev;

/// Failure modes for opaque unmapped-key identity allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxKeyboardKeyRegistryError {
    /// The per-generation token namespace is exhausted; tokens are never wrapped.
    TokenSpaceExhausted,
}

#[derive(Debug, Default)]
struct DeviceKeys {
    held: HashMap<u32, KeyboardSeatKey>,
    next_token: u64,
}

/// Backend-private mapping from evdev transitions to neutral seat identities.
///
/// Every held key is retained, including keys with a known HID identity. This
/// lets device removal recover the native evdev keycode needed to reconcile
/// the seat-level XKB state before the device generation is retired.
#[derive(Debug, Default)]
pub struct LinuxKeyboardKeyRegistry {
    devices: HashMap<DeviceInstanceId, DeviceKeys>,
}

impl LinuxKeyboardKeyRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Resolves one evdev transition.
    ///
    /// Repeated presses return the original identity. An unmatched release
    /// returns `Ok(None)` and never allocates or fabricates a key identity.
    pub fn resolve(
        &mut self,
        device: DeviceInstanceId,
        evdev_key_code: u32,
        pressed: bool,
    ) -> Result<Option<KeyboardSeatKey>, LinuxKeyboardKeyRegistryError> {
        if pressed {
            let state = self.devices.entry(device).or_default();
            if let Some(key) = state.held.get(&evdev_key_code) {
                return Ok(Some(*key));
            }

            let key = if let Some(identity) = physical_key_identity_from_evdev(evdev_key_code) {
                KeyboardSeatKey::Physical(identity)
            } else {
                let token = state
                    .next_token
                    .checked_add(1)
                    .ok_or(LinuxKeyboardKeyRegistryError::TokenSpaceExhausted)?;
                state.next_token = token;
                KeyboardSeatKey::unmapped(device, token)
            };
            state.held.insert(evdev_key_code, key);
            return Ok(Some(key));
        }

        let Some(state) = self.devices.get_mut(&device) else {
            return Ok(None);
        };
        let key = state.held.remove(&evdev_key_code);
        if state.held.is_empty() && state.next_token == 0 {
            self.devices.remove(&device);
        }
        Ok(key)
    }

    /// Retires one device generation and returns every held native/key pair.
    ///
    /// The caller must reconcile these keys with the neutral seat and XKB
    /// state in event order before discarding the returned identities.
    pub fn remove_device(&mut self, device: DeviceInstanceId) -> Vec<(u32, KeyboardSeatKey)> {
        let Some(state) = self.devices.remove(&device) else {
            return Vec::new();
        };
        let mut held = state.held.into_iter().collect::<Vec<_>>();
        held.sort_unstable_by_key(|(evdev_key_code, _)| *evdev_key_code);
        held
    }

    /// Number of currently held keys for one device generation.
    pub fn held_key_count(&self, device: DeviceInstanceId) -> usize {
        self.devices
            .get(&device)
            .map_or(0, |state| state.held.len())
    }
}
