// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Input Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral guided keyboard geometry identification.

use aurea_desktop_api::input::keyboard::{
    KeyboardGeometryDetector, KeyboardIdentificationOutcome, KeyboardIdentificationPosition,
    KeyboardIdentificationPresentation, KeyboardIdentificationPrompt, KeyboardIdentificationState,
    KeyboardKeyObservation, PhysicalKeyIdentity,
};

use aurea_desktop_api::input::DeviceInstanceId;

/// One short-lived identification flow for a newly connected physical keyboard.
///
/// Only the single key requested by the prompt is consumed. The observation is
/// transient and is never retained after classification.
pub struct KeyboardIdentificationAssistant {
    state: KeyboardIdentificationState,
    target_device: Option<DeviceInstanceId>,
}

impl Default for KeyboardIdentificationAssistant {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyboardIdentificationAssistant {
    pub const fn new() -> Self {
        Self {
            state: KeyboardIdentificationState::Idle,
            target_device: None,
        }
    }

    /// Starts (or restarts) the guided geometry check.
    pub fn begin(&mut self, device: DeviceInstanceId) -> KeyboardIdentificationState {
        self.target_device = Some(device);
        let prompt = KeyboardIdentificationPrompt {
            device,
            position: KeyboardIdentificationPosition::RightOfLeftShift,
        };
        self.state = KeyboardIdentificationState::AwaitingKey(prompt);
        self.state
    }

    /// Supplies a key press from the keyboard being identified.
    ///
    /// Releases and events from unrelated devices are ignored. Only the
    /// selected device can complete this identification attempt.
    pub fn observe_key(
        &mut self,
        device: DeviceInstanceId,
        physical_key: Option<PhysicalKeyIdentity>,
        pressed: bool,
        detector: &dyn KeyboardGeometryDetector,
    ) -> Option<KeyboardIdentificationOutcome> {
        let KeyboardIdentificationState::AwaitingKey(prompt) = self.state else {
            return None;
        };
        if !pressed || self.target_device != Some(device) || prompt.device != device {
            return None;
        }

        let observation = KeyboardKeyObservation {
            position: prompt.position,
            physical_key,
        };
        let geometry = detector.detect_geometry(observation);
        // An unrelated key must never be mistaken for the requested physical
        // position. Keep the wizard open so the user can try again.
        if geometry == aurea_desktop_api::input::keyboard::KeyboardGeometry::Unknown {
            return None;
        }
        let outcome = if geometry == aurea_desktop_api::input::keyboard::KeyboardGeometry::Jis {
            KeyboardIdentificationOutcome::NeedsManualSelection
        } else {
            KeyboardIdentificationOutcome::GeometryDetected(geometry)
        };
        self.state = KeyboardIdentificationState::Completed(outcome);
        Some(outcome)
    }

    /// Retires an in-progress identification when its physical keyboard is removed.
    /// A removal for another device leaves the active prompt untouched.
    pub fn device_disconnected(
        &mut self,
        device: DeviceInstanceId,
    ) -> Option<KeyboardIdentificationOutcome> {
        if self.target_device != Some(device) {
            return None;
        }
        Some(self.cancel())
    }

    /// Cancels without changing the active software layout.
    pub fn cancel(&mut self) -> KeyboardIdentificationOutcome {
        self.target_device = None;
        self.state =
            KeyboardIdentificationState::Completed(KeyboardIdentificationOutcome::Cancelled);
        KeyboardIdentificationOutcome::Cancelled
    }

    /// Builds immutable popup content while this device is awaiting identification.
    ///
    /// The caller supplies the current device label from its live inventory; the
    /// assistant does not retain hardware names or any keystroke data.
    pub fn presentation(&self, device_name: &str) -> Option<KeyboardIdentificationPresentation> {
        let KeyboardIdentificationState::AwaitingKey(prompt) = self.state else {
            return None;
        };
        let device_name = device_name.trim();
        Some(KeyboardIdentificationPresentation {
            prompt,
            device_name: device_name.to_owned(),
        })
    }

    pub const fn state(&self) -> KeyboardIdentificationState {
        self.state
    }

    pub fn reset(&mut self) {
        self.target_device = None;
        self.state = KeyboardIdentificationState::Idle;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/keyboard_identification_tests.rs"]
mod tests;
