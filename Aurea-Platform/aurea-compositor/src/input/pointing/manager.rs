// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates pointing-device inventory, preferences, and physical button state.

use std::collections::{HashMap, HashSet};

use crate::input::interaction::{GestureProfile, GestureProfileStore};

use aurea_desktop_api::input::{
    InputDeviceDescriptor, InputDeviceId, InputDeviceProvider, PenSettings, PointerSettings,
    TouchpadApplyReport, TouchpadSettings,
};

use super::{PointingDeviceService, PointingDeviceSettings};
use super::{
    pen_settings_store::PenSettingsStore, pointer_button_store::PointerButtonMappingStore,
    pointer_store::PointerProfileStore, touchpad_store::TouchpadProfileStore,
};

/// Owns the policy state shared by mouse, touchpad, touchscreen, and tablet paths.
///
/// Protocol delivery remains in the compositor's focused event modules. This
/// manager owns device inventory, per-device preferences, and physical button
/// bookkeeping so those concerns do not become fields scattered across the
/// compositor root.
#[derive(Default)]
pub struct PointerManager {
    devices: PointingDeviceService,
    settings: PointingDeviceSettings,
    persistent_touchpads: TouchpadProfileStore,
    persistent_pointers: PointerProfileStore,
    persistent_button_mappings: PointerButtonMappingStore,
    persistent_pens: PenSettingsStore,
    persistent_gestures: GestureProfileStore,
    session_gestures: HashMap<InputDeviceId, GestureProfile>,
    session_pens: HashMap<InputDeviceId, PenSettings>,
    pressed_buttons: HashMap<InputDeviceId, HashSet<u32>>,
    physical_pressed_buttons: HashMap<(InputDeviceId, u32), u32>,
    button_mappings: HashMap<(InputDeviceId, u32), aurea_desktop_api::input::PointerButtonAction>,
    latched_button_mappings: HashMap<(InputDeviceId, u32), Option<u32>>,
    observed_auxiliary_buttons: HashMap<InputDeviceId, HashSet<u32>>,
}

mod buttons;
mod inventory;
mod preferences;
#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/manager/stress.rs"]
mod stress;
#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/manager/tests.rs"]
mod tests;

impl PointerManager {
    /// Creates an empty pointer manager.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the connected pointing-device inventory.
    pub fn devices(&self) -> &PointingDeviceService {
        &self.devices
    }
}
