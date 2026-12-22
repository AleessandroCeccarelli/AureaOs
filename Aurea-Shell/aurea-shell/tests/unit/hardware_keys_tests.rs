// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::{Arc, Mutex};

use aurea_desktop_api::desktop_interaction::{
    HardwareKey, HardwareKeyController, OsdController, OsdKind,
};
use aurea_system_status::{VolumeBackend, VolumeError, VolumeState};

use super::sync_hardware_keys;

struct Fake {
    state: Mutex<VolumeState>,
    broken: bool,
}

impl Fake {
    fn new(percent: u8, muted: bool) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(VolumeState { percent, muted }),
            broken: false,
        })
    }
}

impl VolumeBackend for Fake {
    fn state(&self) -> Result<VolumeState, VolumeError> {
        if self.broken {
            return Err(VolumeError::Unavailable);
        }
        Ok(*self.state.lock().unwrap())
    }
    fn set_percent(&self, percent: u8) -> Result<(), VolumeError> {
        self.state.lock().unwrap().percent = percent;
        Ok(())
    }
    fn toggle_mute(&self) -> Result<(), VolumeError> {
        let mut state = self.state.lock().unwrap();
        state.muted = !state.muted;
        Ok(())
    }
}

fn run(fake: Arc<Fake>, keys: &[HardwareKey]) -> (Arc<Fake>, OsdController) {
    let controller = HardwareKeyController::default();
    let osd = OsdController::default();
    for key in keys {
        controller.press(*key);
    }
    let backend: Arc<dyn VolumeBackend> = fake.clone();
    sync_hardware_keys(&controller, &backend, &osd);
    (fake, osd)
}

#[test]
fn volume_up_steps_and_shows_the_real_level() {
    let (fake, osd) = run(Fake::new(40, false), &[HardwareKey::VolumeUp]);
    assert_eq!(fake.state().unwrap().percent, 45);
    let shown = osd.snapshot().unwrap().event;
    assert_eq!(
        (shown.kind, shown.level_percent, shown.muted),
        (OsdKind::Volume, 45, false)
    );
}

#[test]
fn volume_is_clamped_at_both_ends() {
    let (fake, _) = run(Fake::new(98, false), &[HardwareKey::VolumeUp]);
    assert_eq!(fake.state().unwrap().percent, 100);
    let (fake, _) = run(Fake::new(3, false), &[HardwareKey::VolumeDown]);
    assert_eq!(fake.state().unwrap().percent, 0);
}

#[test]
fn changing_volume_unmutes_and_mute_toggles() {
    let (fake, _) = run(Fake::new(40, true), &[HardwareKey::VolumeDown]);
    let state = fake.state().unwrap();
    assert_eq!((state.percent, state.muted), (35, false));
    let (fake, osd) = run(Fake::new(40, false), &[HardwareKey::VolumeMute]);
    assert!(fake.state().unwrap().muted);
    assert!(osd.snapshot().unwrap().event.muted);
}

#[test]
fn unreachable_audio_shows_nothing_and_brightness_is_ignored() {
    let broken = Arc::new(Fake {
        state: Mutex::new(VolumeState {
            percent: 10,
            muted: false,
        }),
        broken: true,
    });
    let (_, osd) = run(broken, &[HardwareKey::VolumeUp]);
    assert!(osd.snapshot().is_none());
    let (_, osd) = run(Fake::new(10, false), &[HardwareKey::BrightnessUp]);
    assert!(osd.snapshot().is_none());
}
