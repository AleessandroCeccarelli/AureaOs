// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware media keys.
//!
//! The compositor reports key presses (`HardwareKeyController`); this module
//! turns them into actions on the owning services and shows the result on the
//! system OSD:
//!
//! - `volume`: volume up/down/mute on the default output
//!
//! - `brightness`: brightness up/down on the built-in display backlight
//!
//! The OSD always shows the level read back from the service, never a level
//! that was merely requested.

mod brightness;
mod volume;

pub use brightness::{BRIGHTNESS_FLOOR, apply_brightness_key};
pub use volume::apply_volume_key;

use std::sync::Arc;

use aurea_desktop_api::desktop_interaction::{HardwareKey, HardwareKeyController, OsdController};
use aurea_system_status::{BrightnessBackend, VolumeBackend};

/// Applies every pending key press.
pub fn sync_hardware_keys(
    keys: &HardwareKeyController,
    volume: &Arc<dyn VolumeBackend>,
    display: &Arc<dyn BrightnessBackend>,
    osd: &OsdController,
) {
    for key in keys.take() {
        match key {
            HardwareKey::VolumeUp | HardwareKey::VolumeDown | HardwareKey::VolumeMute => {
                apply_volume_key(key, volume.as_ref(), osd);
            }
            HardwareKey::BrightnessUp | HardwareKey::BrightnessDown => {
                apply_brightness_key(key, display.as_ref(), osd);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/hardware_keys_tests.rs"]
mod tests;
