// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! interaction operations for AureaCompositor.

use super::*;

impl AureaCompositor {
    pub fn interaction_engine(&self) -> &InteractionEngine {
        &self.pointing.interaction_engine
    }

    /// Replaces the default desktop gesture bindings after validation.
    ///
    /// Invalid profiles are rejected and the active known-good profile remains
    /// unchanged.
    pub fn set_gesture_profile(
        &mut self,
        profile: GestureProfile,
    ) -> Result<(), crate::input::interaction::GestureProfileError> {
        self.pointing.interaction_engine.set_profile(profile)
    }

    /// Returns the effective gesture profile for one connected touchpad.
    pub fn touchpad_gesture_profile(
        &self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> Option<GestureProfile> {
        self.pointer_manager.touchpad_gesture_profile(device)
    }

    /// Persists and applies one touchpad's gesture profile.
    ///
    /// The pointing manager validates the device class and writes the profile
    /// using its stable physical identity before the live engine is updated.
    pub fn set_touchpad_gesture_profile(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        profile: GestureProfile,
    ) -> bool {
        if !self
            .pointer_manager
            .set_touchpad_gesture_profile(device, profile.clone())
        {
            return false;
        }
        self.pointing.interaction_engine
            .set_device_profile(device, profile)
            .is_ok()
    }
}
