// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tracks touchpad profiles already applied by the live input backend.

use std::collections::HashMap;

use aurea_desktop_api::input::{InputDeviceId, TouchpadSettings};

/// Records applied values, never retaining libinput device handles.
#[derive(Default)]
pub struct AppliedTouchpadSettings {
    profiles: HashMap<InputDeviceId, TouchpadSettings>,
}

impl AppliedTouchpadSettings {
    /// Returns true when the backend should apply the requested profile.
    pub fn needs_apply(&self, device: InputDeviceId, requested: TouchpadSettings) -> bool {
        self.profiles.get(&device) != Some(&requested)
    }

    /// Records a profile after the backend has attempted to apply it.
    pub fn mark_applied(&mut self, device: InputDeviceId, settings: TouchpadSettings) {
        self.profiles.insert(device, settings);
    }

    /// Drops the runtime record when a physical device disconnects.
    pub fn remove(&mut self, device: InputDeviceId) -> bool {
        self.profiles.remove(&device).is_some()
    }

    /// Number of devices with a known applied profile.
    pub fn len(&self) -> usize {
        self.profiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.profiles.is_empty()
    }
}

