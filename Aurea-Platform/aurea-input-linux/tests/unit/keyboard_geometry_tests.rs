// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-input-linux
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
use aurea_desktop_api::input::keyboard::PhysicalKeyIdentity;

fn observation(usage: Option<u16>) -> KeyboardKeyObservation {
    KeyboardKeyObservation {
        position: KeyboardIdentificationPosition::RightOfLeftShift,
        physical_key: usage.map(|usage| PhysicalKeyIdentity::new(0x07, usage).unwrap()),
    }
}

#[test]
fn distinguishes_common_ansi_and_iso_key_positions() {
    let detector = LinuxKeyboardGeometryDetector;
    assert_eq!(
        detector.detect_geometry(observation(Some(0x1d))),
        KeyboardGeometry::Ansi
    );
    assert_eq!(
        detector.detect_geometry(observation(Some(0x32))),
        KeyboardGeometry::Iso
    );
}

#[test]
fn unknown_and_non_matching_positions_are_not_guessed() {
    let detector = LinuxKeyboardGeometryDetector;
    assert_eq!(
        detector.detect_geometry(observation(None)),
        KeyboardGeometry::Unknown
    );
    assert_eq!(
        detector.detect_geometry(KeyboardKeyObservation {
            position: KeyboardIdentificationPosition::RightOfLeftShift,
            physical_key: Some(PhysicalKeyIdentity::new(0x07, 0x04).unwrap()),
        }),
        KeyboardGeometry::Unknown
    );
}
