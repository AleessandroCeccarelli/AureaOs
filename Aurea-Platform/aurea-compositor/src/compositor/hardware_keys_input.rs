// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Recognizes the hardware media keys and reports them to the Shell.
//!
//! The compositor owns the keyboard but not audio or display: a press only
//! becomes a typed `HardwareKey` fact; the Shell decides what it does.

use aurea_desktop_api::desktop_interaction::HardwareKey;

use super::AureaCompositor;

const XF86_MON_BRIGHTNESS_UP: u32 = 0x1008_ff02;
const XF86_MON_BRIGHTNESS_DOWN: u32 = 0x1008_ff03;
const XF86_AUDIO_LOWER_VOLUME: u32 = 0x1008_ff11;
const XF86_AUDIO_MUTE: u32 = 0x1008_ff12;
const XF86_AUDIO_RAISE_VOLUME: u32 = 0x1008_ff13;

/// The media key a keysym stands for, if any.
pub(super) fn hardware_key(keysym: u32) -> Option<HardwareKey> {
    match keysym {
        XF86_AUDIO_RAISE_VOLUME => Some(HardwareKey::VolumeUp),
        XF86_AUDIO_LOWER_VOLUME => Some(HardwareKey::VolumeDown),
        XF86_AUDIO_MUTE => Some(HardwareKey::VolumeMute),
        XF86_MON_BRIGHTNESS_UP => Some(HardwareKey::BrightnessUp),
        XF86_MON_BRIGHTNESS_DOWN => Some(HardwareKey::BrightnessDown),
        _ => None,
    }
}

/// Whether the keysym is a media key (press and release are both consumed).
pub(super) fn is_hardware_key(keysym: u32) -> bool {
    hardware_key(keysym).is_some()
}

#[cfg(test)]
#[path = "../../tests/unit/compositor/hardware_keys_input_tests.rs"]
mod tests;

impl AureaCompositor {
    /// Reports a media key press; returns `true` when the keysym was one.
    pub(super) fn handle_hardware_key(&mut self, keysym: u32) -> bool {
        let Some(key) = hardware_key(keysym) else {
            return false;
        };
        self.desktop_interactions
            .hardware_key_controller()
            .press(key);
        true
    }
}
