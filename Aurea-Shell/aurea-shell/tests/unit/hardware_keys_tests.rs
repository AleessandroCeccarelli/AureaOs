// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::{Arc, Mutex};

use aurea_desktop_api::desktop_interaction::{
    HardwareKey, HardwareKeyController, OsdController, OsdKind,
};
use aurea_system_status::{
    BrightnessBackend, BrightnessError, BrightnessState, VolumeBackend, VolumeError, VolumeState,
};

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

struct Screen(Mutex<Option<u8>>);

impl BrightnessBackend for Screen {
    fn state(&self) -> Result<BrightnessState, BrightnessError> {
        self.0
            .lock()
            .unwrap()
            .map(|percent| BrightnessState { percent })
            .ok_or(BrightnessError::Unavailable)
    }
    fn set_percent(&self, percent: u8) -> Result<(), BrightnessError> {
        let mut level = self.0.lock().unwrap();
        level
            .map(|_| *level = Some(percent))
            .ok_or(BrightnessError::Unavailable)
    }
}

fn press_brightness(level: Option<u8>, key: HardwareKey) -> (Arc<Screen>, OsdController) {
    let controller = HardwareKeyController::default();
    let osd = OsdController::default();
    controller.press(key);
    let screen = Arc::new(Screen(Mutex::new(level)));
    let volume: Arc<dyn VolumeBackend> = Fake::new(0, false);
    let display: Arc<dyn BrightnessBackend> = screen.clone();
    sync_hardware_keys(&controller, &volume, &display, &osd);
    (screen, osd)
}

#[test]
fn brightness_steps_and_shows_the_real_level() {
    let (screen, osd) = press_brightness(Some(50), HardwareKey::BrightnessUp);
    assert_eq!(screen.state().unwrap().percent, 55);
    let shown = osd.snapshot().unwrap().event;
    assert_eq!(
        (shown.kind, shown.level_percent),
        (OsdKind::DisplayBrightness, 55)
    );
}

#[test]
fn brightness_never_goes_black_and_caps_at_full() {
    let (screen, _) = press_brightness(Some(7), HardwareKey::BrightnessDown);
    assert_eq!(screen.state().unwrap().percent, 5);
    let (screen, _) = press_brightness(Some(5), HardwareKey::BrightnessDown);
    assert_eq!(screen.state().unwrap().percent, 5);
    let (screen, _) = press_brightness(Some(98), HardwareKey::BrightnessUp);
    assert_eq!(screen.state().unwrap().percent, 100);
}

#[test]
fn no_backlight_shows_nothing() {
    let (_, osd) = press_brightness(None, HardwareKey::BrightnessUp);
    assert!(osd.snapshot().is_none());
}

fn run(fake: Arc<Fake>, keys: &[HardwareKey]) -> (Arc<Fake>, OsdController) {
    let controller = HardwareKeyController::default();
    let osd = OsdController::default();
    for key in keys {
        controller.press(*key);
    }
    let backend: Arc<dyn VolumeBackend> = fake.clone();
    let display: Arc<dyn BrightnessBackend> = Arc::new(Screen(Mutex::new(None)));
    sync_hardware_keys(&controller, &backend, &display, &osd);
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
fn unreachable_audio_shows_nothing() {
    let broken = Arc::new(Fake {
        state: Mutex::new(VolumeState {
            percent: 10,
            muted: false,
        }),
        broken: true,
    });
    let (_, osd) = run(broken, &[HardwareKey::VolumeUp]);
    assert!(osd.snapshot().is_none());
}
