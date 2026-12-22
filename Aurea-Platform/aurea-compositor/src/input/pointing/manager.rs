// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates pointing-device inventory, preferences, and physical button state.

use std::collections::HashMap;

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
    touchpad_gestures: aurea_input::TouchpadGestureManager,
    session_pens: HashMap<InputDeviceId, PenSettings>,
    mouse: aurea_input::MouseManager,
    mouse_buttons: aurea_input::MouseButtonManager,
    tablet: aurea_input::TabletInputManager,
    tablet_pad: aurea_input::TabletPadManager,
}

mod buttons;
mod inventory;
mod preferences;
#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/manager/tests.rs"]
mod tests;

impl PointerManager {
    /// Creates an empty pointer manager.
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies a normalized tablet-pad event through AureaOS-owned state.
    pub fn apply_tablet_pad_event(
        &mut self,
        device: InputDeviceId,
        event: aurea_desktop_api::input::InputTabletPadEvent,
    ) -> aurea_input::TabletPadTransition {
        let Some(event) = aurea_input::TabletInputManager::normalize_pad_event(event) else {
            return aurea_input::TabletPadTransition::Unchanged;
        };
        self.tablet_pad.apply(device, event)
    }

    /// Clears tablet-pad state after physical device removal.
    pub fn remove_tablet_pad(&mut self, device: InputDeviceId) -> bool {
        self.tablet_pad.remove_device(device)
    }

    /// Returns the connected pointing-device inventory.
    pub fn devices(&self) -> &PointingDeviceService {
        &self.devices
    }
}
