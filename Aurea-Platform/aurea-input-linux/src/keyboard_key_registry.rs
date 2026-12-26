// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resolves Linux keyboard transitions into neutral seat-key identities.

use std::collections::HashMap;

use aurea_desktop_api::input::{DeviceInstanceId, keyboard::PhysicalKeyIdentity};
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
    held_unmapped: HashMap<u32, u64>,
    next_token: u64,
}

/// Backend-private mapping from evdev transitions to neutral seat identities.
///
/// Known keys use their standardized HID identity. Unmapped keys receive an
/// opaque token stable for the complete held interval and scoped to one device
/// generation. Callers must serialize transitions per device.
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
    /// An unmatched release of an unmapped key returns `Ok(None)`; it never
    /// allocates an identity. A repeated press returns the original identity.
    pub fn resolve(
        &mut self,
        device: DeviceInstanceId,
        evdev_key_code: u32,
        pressed: bool,
    ) -> Result<Option<KeyboardSeatKey>, LinuxKeyboardKeyRegistryError> {
        if let Some(identity) = physical_key_identity_from_evdev(evdev_key_code) {
            return Ok(Some(KeyboardSeatKey::Physical(identity)));
        }

        if !pressed {
            let Some(state) = self.devices.get_mut(&device) else {
                return Ok(None);
            };
            let Some(token) = state.held_unmapped.remove(&evdev_key_code) else {
                return Ok(None);
            };
            if state.held_unmapped.is_empty() && state.next_token == 0 {
                self.devices.remove(&device);
            }
            return Ok(Some(KeyboardSeatKey::unmapped(device, token)));
        }

        let state = self.devices.entry(device).or_default();
        if let Some(token) = state.held_unmapped.get(&evdev_key_code) {
            return Ok(Some(KeyboardSeatKey::unmapped(device, *token)));
        }

        let token = state.next_token.checked_add(1)
            .ok_or(LinuxKeyboardKeyRegistryError::TokenSpaceExhausted)?;
        state.next_token = token;
        state.held_unmapped.insert(evdev_key_code, token);
        Ok(Some(KeyboardSeatKey::unmapped(device, token)))
    }

    /// Clears all opaque identities for exactly one connection generation.
    ///
    /// The caller must also remove that device from the neutral seat, which
    /// synthesizes the final logical releases.
    pub fn remove_device(&mut self, device: DeviceInstanceId) {
        self.devices.remove(&device);
    }

    /// Number of currently held unmapped keys for one device generation.
    pub fn held_unmapped_count(&self, device: DeviceInstanceId) -> usize {
        self.devices
            .get(&device)
            .map_or(0, |state| state.held_unmapped.len())
    }
}

#[allow(dead_code)]
fn _identity_type_is_copy(_: PhysicalKeyIdentity) {}
