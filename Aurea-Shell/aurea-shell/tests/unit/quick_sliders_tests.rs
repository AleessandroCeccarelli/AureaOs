// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aurea_desktop_api::desktop_interaction::{QuickSlider, QuickSlidersController};
use aurea_system_status::{
    BrightnessBackend, BrightnessError, BrightnessState, VolumeBackend, VolumeError, VolumeState,
};

use super::QuickSlidersService;

struct Audio(Mutex<Option<VolumeState>>);

impl VolumeBackend for Audio {
    fn state(&self) -> Result<VolumeState, VolumeError> {
        (*self.0.lock().unwrap()).ok_or(VolumeError::Unavailable)
    }
    fn set_percent(&self, percent: u8) -> Result<(), VolumeError> {
        self.0
            .lock()
            .unwrap()
            .as_mut()
            .map(|s| s.percent = percent)
            .ok_or(VolumeError::Unavailable)
    }
    fn toggle_mute(&self) -> Result<(), VolumeError> {
        self.0
            .lock()
            .unwrap()
            .as_mut()
            .map(|s| s.muted = !s.muted)
            .ok_or(VolumeError::Unavailable)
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

struct Rig {
    sliders: QuickSlidersController,
    service: QuickSlidersService,
    audio: Arc<Audio>,
    screen: Arc<Screen>,
    t0: Instant,
}

fn rig(volume: Option<VolumeState>, brightness: Option<u8>) -> Rig {
    let sliders = QuickSlidersController::default();
    let audio = Arc::new(Audio(Mutex::new(volume)));
    let screen = Arc::new(Screen(Mutex::new(brightness)));
    let service = QuickSlidersService::new(sliders.clone(), audio.clone(), screen.clone());
    Rig {
        sliders,
        service,
        audio,
        screen,
        t0: Instant::now(),
    }
}

fn vol(percent: u8, muted: bool) -> Option<VolumeState> {
    Some(VolumeState { percent, muted })
}

#[test]
fn nothing_is_read_while_the_panel_is_closed() {
    let rig = rig(vol(30, false), Some(60));
    rig.service.sync(false, rig.t0);
    assert!(!rig.sliders.is_available(QuickSlider::Volume));
}

#[test]
fn opening_the_panel_publishes_real_levels_and_absent_services_stay_hidden() {
    let rig = rig(vol(30, true), None);
    rig.service.sync(true, rig.t0);
    let shown = rig.sliders.snapshot();
    assert_eq!(shown.volume.map(|v| (v.percent, v.muted)), Some((30, true)));
    assert_eq!(shown.brightness, None);
}

#[test]
fn the_open_panel_refreshes_once_a_second() {
    let rig = rig(vol(30, false), Some(60));
    rig.service.sync(true, rig.t0);
    rig.audio.set_percent(55).unwrap();
    rig.service.sync(true, rig.t0 + Duration::from_millis(400));
    assert_eq!(rig.sliders.snapshot().volume.unwrap().percent, 30);
    rig.service.sync(true, rig.t0 + Duration::from_millis(1100));
    assert_eq!(rig.sliders.snapshot().volume.unwrap().percent, 55);
}

#[test]
fn reopening_shows_current_levels_immediately() {
    let rig = rig(vol(30, false), Some(60));
    rig.service.sync(true, rig.t0);
    rig.service.sync(false, rig.t0 + Duration::from_millis(100));
    rig.audio.set_percent(10).unwrap();
    rig.service.sync(true, rig.t0 + Duration::from_millis(200));
    assert_eq!(rig.sliders.snapshot().volume.unwrap().percent, 10);
}

#[test]
fn dragging_applies_the_level_and_unmutes_volume() {
    let rig = rig(vol(30, true), Some(60));
    rig.service.sync(true, rig.t0);
    rig.sliders.begin_drag(QuickSlider::Volume);
    rig.sliders.set_level(QuickSlider::Volume, 72);
    rig.sliders.end_drag();
    rig.service.sync(true, rig.t0 + Duration::from_millis(50));
    let state = rig.audio.state().unwrap();
    assert_eq!((state.percent, state.muted), (72, false));
    assert_eq!(rig.sliders.snapshot().volume.unwrap().percent, 72);
}

#[test]
fn brightness_never_drops_below_the_floor() {
    let rig = rig(vol(30, false), Some(60));
    rig.service.sync(true, rig.t0);
    rig.sliders.set_level(QuickSlider::Brightness, 0);
    rig.service.sync(true, rig.t0 + Duration::from_millis(50));
    assert_eq!(rig.screen.state().unwrap().percent, 5);
}

#[test]
fn the_mute_glyph_toggles_mute() {
    let rig = rig(vol(30, false), None);
    rig.service.sync(true, rig.t0);
    rig.sliders.toggle_volume_mute();
    rig.service.sync(true, rig.t0 + Duration::from_millis(50));
    assert!(rig.sliders.snapshot().volume.unwrap().muted);
}
