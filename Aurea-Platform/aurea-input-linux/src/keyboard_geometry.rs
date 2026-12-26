// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Linux evdev adapter for the guided keyboard geometry check.

use aurea_desktop_api::input::keyboard::{
    KeyboardGeometry, KeyboardGeometryDetector, KeyboardIdentificationPosition,
    KeyboardKeyObservation,
};

/// Classifies the key immediately to the right of left Shift using Linux
/// evdev key codes. This identifies ANSI versus ISO geometry only; it does
/// not infer the printed language or select an XKB layout.
pub struct LinuxKeyboardGeometryDetector;

impl KeyboardGeometryDetector for LinuxKeyboardGeometryDetector {
    fn detect_geometry(&self, observation: KeyboardKeyObservation) -> KeyboardGeometry {
        if observation.position != KeyboardIdentificationPosition::RightOfLeftShift {
            return KeyboardGeometry::Unknown;
        }

        match observation.evdev_key_code {
            // Linux KEY_Z: the expected key at this position on ANSI boards.
            44 => KeyboardGeometry::Ansi,
            // Linux KEY_102ND: the extra ISO key beside left Shift.
            86 => KeyboardGeometry::Iso,
            // JIS and non-standard layouts need a different guided sequence.
            _ => KeyboardGeometry::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observation(code: u32) -> KeyboardKeyObservation {
        KeyboardKeyObservation {
            position: KeyboardIdentificationPosition::RightOfLeftShift,
            evdev_key_code: code,
        }
    }

    #[test]
    fn distinguishes_common_ansi_and_iso_key_positions() {
        let detector = LinuxKeyboardGeometryDetector;
        assert_eq!(
            detector.detect_geometry(observation(44)),
            KeyboardGeometry::Ansi
        );
        assert_eq!(
            detector.detect_geometry(observation(86)),
            KeyboardGeometry::Iso
        );
    }

    #[test]
    fn unknown_and_non_matching_positions_are_not_guessed() {
        let detector = LinuxKeyboardGeometryDetector;
        assert_eq!(
            detector.detect_geometry(observation(0)),
            KeyboardGeometry::Unknown
        );
        assert_eq!(
            detector.detect_geometry(KeyboardKeyObservation {
                position: KeyboardIdentificationPosition::RightOfLeftShift,
                evdev_key_code: 30,
            }),
            KeyboardGeometry::Unknown
        );
    }
}
