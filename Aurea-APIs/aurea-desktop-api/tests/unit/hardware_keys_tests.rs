// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::desktop_interaction::{HardwareKey, HardwareKeyController};

#[test]
fn presses_come_back_in_order_once() {
    let keys = HardwareKeyController::default();
    keys.press(HardwareKey::VolumeUp);
    keys.press(HardwareKey::VolumeMute);
    assert_eq!(
        keys.take(),
        [HardwareKey::VolumeUp, HardwareKey::VolumeMute]
    );
    assert!(keys.take().is_empty());
}

#[test]
fn queue_is_bounded_and_keeps_the_latest() {
    let keys = HardwareKeyController::default();
    for _ in 0..100 {
        keys.press(HardwareKey::VolumeUp);
    }
    keys.press(HardwareKey::BrightnessDown);
    let taken = keys.take();
    assert_eq!(taken.len(), 32);
    assert_eq!(taken.last(), Some(&HardwareKey::BrightnessDown));
}
