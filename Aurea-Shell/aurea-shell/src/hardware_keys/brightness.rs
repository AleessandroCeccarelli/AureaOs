// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Brightness keys: change the built-in display, then show what it really is.

use aurea_desktop_api::desktop_interaction::{HardwareKey, OsdController, OsdEvent, OsdKind};
use aurea_system_status::BrightnessBackend;

/// One key press changes the brightness by this many percent points.
pub const BRIGHTNESS_STEP: u8 = 5;
/// Keys never go below this, so the screen cannot be turned black by accident.
pub const BRIGHTNESS_FLOOR: u8 = 5;

/// Applies a brightness key. The OSD shows the level read back from the
/// display; with no backlight (or no permission) nothing is shown.
pub fn apply_brightness_key(
    key: HardwareKey,
    display: &dyn BrightnessBackend,
    osd: &OsdController,
) {
    let Ok(current) = display.state() else {
        return;
    };
    let target = match key {
        HardwareKey::BrightnessUp => current.percent.saturating_add(BRIGHTNESS_STEP).min(100),
        HardwareKey::BrightnessDown => current
            .percent
            .saturating_sub(BRIGHTNESS_STEP)
            .max(BRIGHTNESS_FLOOR.min(current.percent)),
        _ => return,
    };
    if display.set_percent(target).is_err() {
        return;
    }
    if let Ok(state) = display.state() {
        osd.show(OsdEvent {
            kind: OsdKind::DisplayBrightness,
            level_percent: state.percent,
            muted: false,
        });
    }
}
