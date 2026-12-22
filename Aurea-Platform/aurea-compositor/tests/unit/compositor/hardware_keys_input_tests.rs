// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_desktop_api::desktop_interaction::HardwareKey;

use super::{hardware_key, is_hardware_key};

#[test]
fn xf86_keysyms_map_to_media_keys() {
    assert_eq!(hardware_key(0x1008ff13), Some(HardwareKey::VolumeUp));
    assert_eq!(hardware_key(0x1008ff11), Some(HardwareKey::VolumeDown));
    assert_eq!(hardware_key(0x1008ff12), Some(HardwareKey::VolumeMute));
    assert_eq!(hardware_key(0x1008ff02), Some(HardwareKey::BrightnessUp));
    assert_eq!(hardware_key(0x1008ff03), Some(HardwareKey::BrightnessDown));
}

#[test]
fn ordinary_keys_are_not_media_keys() {
    assert!(!is_hardware_key(0x61));
    assert!(!is_hardware_key(0xff1b));
}
