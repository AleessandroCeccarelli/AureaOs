// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Volume keys: change the default output, then show what it really is.

use aurea_desktop_api::desktop_interaction::{HardwareKey, OsdController, OsdEvent, OsdKind};
use aurea_system_status::{VolumeBackend, VolumeState};

/// One key press changes the volume by this many percent points.
pub const VOLUME_STEP: u8 = 5;

fn show(osd: &OsdController, state: VolumeState) {
    osd.show(OsdEvent {
        kind: OsdKind::Volume,
        level_percent: state.percent,
        muted: state.muted,
    });
}

/// Applies a volume key. The OSD shows the level read back from the audio
/// service; if the service cannot be reached nothing is shown.
pub fn apply_volume_key(key: HardwareKey, volume: &dyn VolumeBackend, osd: &OsdController) {
    let Ok(current) = volume.state() else {
        return;
    };
    let changed = match key {
        HardwareKey::VolumeMute => volume.toggle_mute(),
        HardwareKey::VolumeUp | HardwareKey::VolumeDown => {
            // Changing the volume of a muted output unmutes it, as on Windows.
            if current.muted {
                let _ = volume.toggle_mute();
            }
            let target = if key == HardwareKey::VolumeUp {
                current.percent.saturating_add(VOLUME_STEP).min(100)
            } else {
                current.percent.saturating_sub(VOLUME_STEP)
            };
            volume.set_percent(target)
        }
        _ => return,
    };
    if changed.is_err() {
        return;
    }
    if let Ok(state) = volume.state() {
        show(osd, state);
    }
}
