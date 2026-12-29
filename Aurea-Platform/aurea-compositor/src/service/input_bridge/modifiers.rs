// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! The modifier state sent to clients.
//!
//! This follows the standard modifier keys of the default keymap (shift,
//! lock, control, alt, num lock, logo) by their Linux key codes. It stands in
//! until the compositor keeps a real xkb state for the keymap it sends: a
//! layout that remaps modifiers is not followed.

use aurea_wayland::KeyboardModifiers;

const KEY_LEFTCTRL: u32 = 29;
const KEY_LEFTSHIFT: u32 = 42;
const KEY_RIGHTSHIFT: u32 = 54;
const KEY_LEFTALT: u32 = 56;
const KEY_CAPSLOCK: u32 = 58;
const KEY_NUMLOCK: u32 = 69;
const KEY_RIGHTCTRL: u32 = 97;
const KEY_RIGHTALT: u32 = 100;
const KEY_LEFTMETA: u32 = 125;
const KEY_RIGHTMETA: u32 = 126;

const SHIFT: u32 = 1 << 0;
const LOCK: u32 = 1 << 1;
const CONTROL: u32 = 1 << 2;
const ALT: u32 = 1 << 3;
const NUM_LOCK: u32 = 1 << 4;
const LOGO: u32 = 1 << 6;

/// Which modifier keys are down and which locks are on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModifierTracker {
    held: u32,
    // How many keys hold each bit, so releasing one of two shifts keeps it.
    shift_keys: u8,
    control_keys: u8,
    alt_keys: u8,
    logo_keys: u8,
    locked: u32,
}

impl ModifierTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies one key event. Returns the new state when it changed.
    pub fn key(&mut self, key: u32, pressed: bool) -> Option<KeyboardModifiers> {
        let before = self.state();
        match key {
            KEY_LEFTSHIFT | KEY_RIGHTSHIFT => count(&mut self.shift_keys, pressed),
            KEY_LEFTCTRL | KEY_RIGHTCTRL => count(&mut self.control_keys, pressed),
            KEY_LEFTALT | KEY_RIGHTALT => count(&mut self.alt_keys, pressed),
            KEY_LEFTMETA | KEY_RIGHTMETA => count(&mut self.logo_keys, pressed),
            KEY_CAPSLOCK if pressed => self.locked ^= LOCK,
            KEY_NUMLOCK if pressed => self.locked ^= NUM_LOCK,
            _ => return None,
        }
        self.held = bit(self.shift_keys, SHIFT)
            | bit(self.control_keys, CONTROL)
            | bit(self.alt_keys, ALT)
            | bit(self.logo_keys, LOGO);
        let after = self.state();
        (after != before).then_some(after)
    }

    pub fn state(&self) -> KeyboardModifiers {
        KeyboardModifiers {
            depressed: self.held,
            latched: 0,
            locked: self.locked,
            group: 0,
        }
    }
}

fn count(keys: &mut u8, pressed: bool) {
    *keys = if pressed {
        keys.saturating_add(1)
    } else {
        keys.saturating_sub(1)
    };
}

fn bit(keys: u8, mask: u32) -> u32 {
    if keys > 0 { mask } else { 0 }
}
