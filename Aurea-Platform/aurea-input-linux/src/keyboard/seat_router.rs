// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Orders physical keyboard ownership against logical seat/XKB transitions.

use std::collections::{HashMap, HashSet};

use aurea_desktop_api::input::DeviceInstanceId;
use aurea_input::{KeyboardSeatKey, KeyboardSeatManager, KeyboardTransition};

use crate::{LinuxKeyboardKeyRegistry, LinuxKeyboardKeyRegistryError, XkbKeyDirection};

/// XKB operation requested by the ordered seat consumer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxKeyboardXkbAction {
    /// Apply one logical transition to the seat's sole XKB state.
    Update {
        evdev_key_code: u32,
        direction: XkbKeyDirection,
    },
    /// Read the current symbol for a repeat without mutating XKB state.
    ReadRepeat { evdev_key_code: u32 },
}

/// One physical transition after seat ownership has been accounted for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinuxKeyboardSeatResult {
    pub key: KeyboardSeatKey,
    pub transition: KeyboardTransition,
    pub xkb_action: Option<LinuxKeyboardXkbAction>,
}

/// Failure to resolve a physical key transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxKeyboardSeatRouterError {
    KeyRegistry(LinuxKeyboardKeyRegistryError),
}

/// Coordinates the Linux key registry and hardware-neutral logical seat.
///
/// The caller owns one instance on the ordered input-consumer execution
/// context and applies returned XKB actions to exactly one seat XKB state.
#[derive(Debug, Default)]
pub struct LinuxKeyboardSeatRouter {
    registry: LinuxKeyboardKeyRegistry,
    xkb_keycodes: HashMap<KeyboardSeatKey, u32>,
}

impl LinuxKeyboardSeatRouter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies one ordered evdev key transition.
    ///
    /// An unmatched unmapped release is safely ignored.
    pub fn update(
        &mut self,
        device: DeviceInstanceId,
        seat: &mut KeyboardSeatManager,
        evdev_key_code: u32,
        pressed: bool,
    ) -> Result<Option<LinuxKeyboardSeatResult>, LinuxKeyboardSeatRouterError> {
        let key = self
            .registry
            .resolve(device, evdev_key_code, pressed)
            .map_err(LinuxKeyboardSeatRouterError::KeyRegistry)?;
        let Some(key) = key else {
            return Ok(None);
        };

        let transition = seat.update(device, key, pressed);
        let xkb_action = match transition {
            KeyboardTransition::Pressed => {
                self.xkb_keycodes.insert(key, evdev_key_code);
                Some(LinuxKeyboardXkbAction::Update {
                    evdev_key_code,
                    direction: XkbKeyDirection::Pressed,
                })
            }
            KeyboardTransition::Released => {
                self.xkb_keycodes
                    .remove(&key)
                    .map(|original_code| LinuxKeyboardXkbAction::Update {
                        evdev_key_code: original_code,
                        direction: XkbKeyDirection::Released,
                    })
            }
            KeyboardTransition::Repeat => {
                self.xkb_keycodes.get(&key).copied().map(|original_code| {
                    LinuxKeyboardXkbAction::ReadRepeat {
                        evdev_key_code: original_code,
                    }
                })
            }
            KeyboardTransition::SuppressedPress
            | KeyboardTransition::SuppressedRelease
            | KeyboardTransition::UnmatchedRelease
            | KeyboardTransition::InvalidKeyScope => None,
        };

        Ok(Some(LinuxKeyboardSeatResult {
            key,
            transition,
            xkb_action,
        }))
    }

    /// Retires a device generation and returns only final logical XKB releases.
    ///
    /// The registry is drained first to retain the native key mapping. The
    /// neutral seat then determines which keys lost their final physical owner.
    pub fn remove_device(
        &mut self,
        device: DeviceInstanceId,
        seat: &mut KeyboardSeatManager,
    ) -> Vec<LinuxKeyboardXkbAction> {
        let held = self.registry.remove_device(device);
        let final_releases = seat
            .remove_device(device)
            .into_iter()
            .collect::<HashSet<_>>();

        let mut actions = held
            .into_iter()
            .filter_map(|(_native_code, key)| {
                if !final_releases.contains(&key) {
                    return None;
                }
                self.xkb_keycodes.remove(&key).map(|evdev_key_code| {
                    LinuxKeyboardXkbAction::Update {
                        evdev_key_code,
                        direction: XkbKeyDirection::Released,
                    }
                })
            })
            .collect::<Vec<_>>();

        actions.sort_by_key(|action| match action {
            LinuxKeyboardXkbAction::Update { evdev_key_code, .. }
            | LinuxKeyboardXkbAction::ReadRepeat { evdev_key_code } => *evdev_key_code,
        });
        actions
    }

    pub fn pressed_keys(&self, seat: &KeyboardSeatManager) -> Vec<KeyboardSeatKey> {
        seat.pressed_keys()
    }
}
