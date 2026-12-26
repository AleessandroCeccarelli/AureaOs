// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Input Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral guided keyboard geometry identification.

use aurea_desktop_api::input::keyboard::{
    KeyboardGeometryDetector, KeyboardIdentificationOutcome, KeyboardIdentificationPosition,
    KeyboardIdentificationPresentation, KeyboardIdentificationPrompt, KeyboardIdentificationState,
    KeyboardKeyObservation,
};

/// One short-lived identification flow for a newly connected physical keyboard.
///
/// Only the single key requested by the prompt is consumed. The observation is
/// transient and is never retained after classification.
pub struct KeyboardIdentificationAssistant {
    state: KeyboardIdentificationState,
    target_device: Option<aurea_desktop_api::input::InputDeviceId>,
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
    pub fn begin(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> KeyboardIdentificationState {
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
        device: aurea_desktop_api::input::InputDeviceId,
        evdev_key_code: u32,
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
            evdev_key_code,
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
        device: aurea_desktop_api::input::InputDeviceId,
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
mod tests {
    use super::*;
    use aurea_desktop_api::input::keyboard::KeyboardGeometry;

    struct FixedDetector(KeyboardGeometry);

    impl KeyboardGeometryDetector for FixedDetector {
        fn detect_geometry(&self, _observation: KeyboardKeyObservation) -> KeyboardGeometry {
            self.0
        }
    }

    #[test]
    fn prompts_for_the_discriminating_key_next_to_left_shift() {
        let mut assistant = KeyboardIdentificationAssistant::new();
        assert_eq!(
            assistant.begin(aurea_desktop_api::input::InputDeviceId(7)),
            KeyboardIdentificationState::AwaitingKey(KeyboardIdentificationPrompt {
                device: aurea_desktop_api::input::InputDeviceId(7),
                position: KeyboardIdentificationPosition::RightOfLeftShift,
            })
        );
    }

    #[test]
    fn ignores_key_release_until_the_requested_key_is_pressed() {
        let mut assistant = KeyboardIdentificationAssistant::new();
        assistant.begin(aurea_desktop_api::input::InputDeviceId(7));
        let detector = FixedDetector(KeyboardGeometry::Iso);
        assert_eq!(
            assistant.observe_key(
                aurea_desktop_api::input::InputDeviceId(7),
                86,
                false,
                &detector
            ),
            None
        );
        assert!(matches!(
            assistant.state(),
            KeyboardIdentificationState::AwaitingKey(_)
        ));
        assert_eq!(
            assistant.observe_key(
                aurea_desktop_api::input::InputDeviceId(7),
                86,
                true,
                &detector
            ),
            Some(KeyboardIdentificationOutcome::GeometryDetected(
                KeyboardGeometry::Iso
            ))
        );
    }

    #[test]
    fn ignores_keys_from_a_different_keyboard() {
        let mut assistant = KeyboardIdentificationAssistant::new();
        assistant.begin(aurea_desktop_api::input::InputDeviceId(7));
        assert_eq!(
            assistant.observe_key(
                aurea_desktop_api::input::InputDeviceId(8),
                86,
                true,
                &FixedDetector(KeyboardGeometry::Iso)
            ),
            None
        );
        assert!(matches!(
            assistant.state(),
            KeyboardIdentificationState::AwaitingKey(_)
        ));
    }

    #[test]
    fn jis_geometry_requires_manual_selection() {
        let mut assistant = KeyboardIdentificationAssistant::new();
        assistant.begin(aurea_desktop_api::input::InputDeviceId(7));
        assert_eq!(
            assistant.observe_key(
                aurea_desktop_api::input::InputDeviceId(7),
                0,
                true,
                &FixedDetector(KeyboardGeometry::Jis)
            ),
            Some(KeyboardIdentificationOutcome::NeedsManualSelection)
        );
    }

    #[test]
    fn keeps_waiting_when_the_pressed_key_does_not_identify_geometry() {
        let mut assistant = KeyboardIdentificationAssistant::new();
        let device = aurea_desktop_api::input::InputDeviceId(7);
        assistant.begin(device);
        assert_eq!(
            assistant.observe_key(device, 30, true, &FixedDetector(KeyboardGeometry::Unknown)),
            None
        );
        assert!(matches!(
            assistant.state(),
            KeyboardIdentificationState::AwaitingKey(_)
        ));
    }

    #[test]
    fn disconnecting_the_target_keyboard_cancels_identification() {
        let mut assistant = KeyboardIdentificationAssistant::new();
        assistant.begin(aurea_desktop_api::input::InputDeviceId(7));
        assert_eq!(
            assistant.device_disconnected(aurea_desktop_api::input::InputDeviceId(7)),
            Some(KeyboardIdentificationOutcome::Cancelled)
        );
        assert_eq!(
            assistant.state(),
            KeyboardIdentificationState::Completed(KeyboardIdentificationOutcome::Cancelled)
        );
    }

    #[test]
    fn disconnecting_an_unrelated_keyboard_does_not_cancel_identification() {
        let mut assistant = KeyboardIdentificationAssistant::new();
        assistant.begin(aurea_desktop_api::input::InputDeviceId(7));
        assert_eq!(
            assistant.device_disconnected(aurea_desktop_api::input::InputDeviceId(8)),
            None
        );
        assert!(matches!(
            assistant.state(),
            KeyboardIdentificationState::AwaitingKey(_)
        ));
    }

    #[test]
    fn exposes_popup_content_only_while_waiting_for_a_key() {
        let mut assistant = KeyboardIdentificationAssistant::new();
        let device = aurea_desktop_api::input::InputDeviceId(11);
        assert!(assistant.presentation("USB Keyboard").is_none());

        assistant.begin(device);
        let presentation = assistant.presentation("  USB Keyboard  ").unwrap();
        assert_eq!(presentation.device_name, "USB Keyboard");
        assert_eq!(presentation.prompt.device, device);
        assert_eq!(
            presentation.prompt.position,
            KeyboardIdentificationPosition::RightOfLeftShift
        );

        assistant.cancel();
        assert!(assistant.presentation("USB Keyboard").is_none());
    }

    #[test]
    fn leaves_empty_device_label_for_localized_renderer_fallback() {
        let mut assistant = KeyboardIdentificationAssistant::new();
        assistant.begin(aurea_desktop_api::input::InputDeviceId(12));
        assert_eq!(assistant.presentation("   ").unwrap().device_name, "");
    }

    #[test]
    fn cancellation_does_not_apply_a_layout() {
        let mut assistant = KeyboardIdentificationAssistant::new();
        assistant.begin(aurea_desktop_api::input::InputDeviceId(7));
        assert_eq!(assistant.cancel(), KeyboardIdentificationOutcome::Cancelled);
        assert_eq!(
            assistant.state(),
            KeyboardIdentificationState::Completed(KeyboardIdentificationOutcome::Cancelled)
        );
    }
}
