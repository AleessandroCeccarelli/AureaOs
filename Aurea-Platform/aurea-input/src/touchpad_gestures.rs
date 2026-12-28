// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral ownership of per-device touchpad gesture profiles.

use std::collections::HashMap;

use aurea_desktop_api::input::{
    GestureProfile, GestureProfileError, InputDeviceId, InputDeviceKind, InputDeviceProvider,
};

/// Why a touchpad gesture profile update was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchpadGestureManagerError {
    InvalidProfile(GestureProfileError),
    DeviceUnavailable,
}

/// Owns validated gesture policy independently from gesture event decoding and
/// desktop action dispatch. Persistent storage remains an external adapter.
#[derive(Debug, Clone, Default)]
pub struct TouchpadGestureManager {
    default_profile: GestureProfile,
    device_profiles: HashMap<InputDeviceId, GestureProfile>,
}

impl TouchpadGestureManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the shared fallback profile after validation.
    pub fn set_default_profile(
        &mut self,
        profile: GestureProfile,
    ) -> Result<(), GestureProfileError> {
        profile.validate()?;
        self.default_profile = profile;
        Ok(())
    }

    pub fn default_profile(&self) -> &GestureProfile {
        &self.default_profile
    }

    /// Assigns a validated profile only to a currently registered touchpad.
    pub fn set_device_profile(
        &mut self,
        provider: &impl InputDeviceProvider,
        device: InputDeviceId,
        profile: GestureProfile,
    ) -> Result<(), TouchpadGestureManagerError> {
        profile
            .validate()
            .map_err(TouchpadGestureManagerError::InvalidProfile)?;
        if !provider
            .device(device)
            .is_some_and(|descriptor| descriptor.kind == InputDeviceKind::Touchpad)
        {
            return Err(TouchpadGestureManagerError::DeviceUnavailable);
        }
        self.device_profiles.insert(device, profile);
        Ok(())
    }

    /// Returns the effective profile, using the shared default when absent.
    pub fn device_profile(&self, device: InputDeviceId) -> &GestureProfile {
        self.device_profiles
            .get(&device)
            .unwrap_or(&self.default_profile)
    }

    pub fn remove_device(&mut self, device: InputDeviceId) -> bool {
        self.device_profiles.remove(&device).is_some()
    }

    pub fn reconcile_kind(&mut self, device: InputDeviceId, kind: InputDeviceKind) {
        if kind != InputDeviceKind::Touchpad {
            self.device_profiles.remove(&device);
        }
    }

    pub fn len(&self) -> usize {
        self.device_profiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.device_profiles.is_empty()
    }
}

#[cfg(test)]
#[path = "../tests/unit/touchpad_gestures_tests.rs"]
mod tests;
