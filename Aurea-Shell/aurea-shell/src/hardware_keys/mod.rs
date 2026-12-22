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
//! Brightness keys are accepted but do nothing yet: there is no display
//! backlight service, and the OSD must never show a level that was not set.

mod volume;

pub use volume::apply_volume_key;

use std::sync::Arc;

use aurea_desktop_api::desktop_interaction::{HardwareKey, HardwareKeyController, OsdController};
use aurea_system_status::VolumeBackend;

/// Applies every pending key press.
pub fn sync_hardware_keys(
    keys: &HardwareKeyController,
    volume: &Arc<dyn VolumeBackend>,
    osd: &OsdController,
) {
    for key in keys.take() {
        match key {
            HardwareKey::VolumeUp | HardwareKey::VolumeDown | HardwareKey::VolumeMute => {
                apply_volume_key(key, volume.as_ref(), osd);
            }
            HardwareKey::BrightnessUp | HardwareKey::BrightnessDown => {}
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/hardware_keys_tests.rs"]
mod tests;
