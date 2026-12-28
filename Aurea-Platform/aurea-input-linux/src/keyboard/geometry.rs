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
#[path = "../../tests/unit/keyboard_geometry_tests.rs"]
mod tests;
