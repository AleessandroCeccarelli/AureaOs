// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Linux evdev adapter for the hardware-neutral keyboard geometry contract.

use aurea_desktop_api::input::keyboard::{
    KeyboardGeometry, KeyboardGeometryDetector, KeyboardIdentificationPosition,
    KeyboardKeyObservation,
};

/// Classifies the key immediately to the right of left Shift using a
/// standardized physical HID identity. Native evdev values are translated
/// before this contract is called.
pub struct LinuxKeyboardGeometryDetector;

impl KeyboardGeometryDetector for LinuxKeyboardGeometryDetector {
    fn detect_geometry(&self, observation: KeyboardKeyObservation) -> KeyboardGeometry {
        if observation.position != KeyboardIdentificationPosition::RightOfLeftShift {
            return KeyboardGeometry::Unknown;
        }

        match observation.physical_key {
            Some(identity) if identity.usage_page == 0x07 && identity.usage == 0x1d => {
                KeyboardGeometry::Ansi
            }
            Some(identity) if identity.usage_page == 0x07 && identity.usage == 0x32 => {
                KeyboardGeometry::Iso
            }
            _ => KeyboardGeometry::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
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
}
