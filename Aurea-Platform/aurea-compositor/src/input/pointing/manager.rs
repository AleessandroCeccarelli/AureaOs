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

    /// Validates native tablet coordinates and axes through AureaOS policy.
    pub fn normalize_tablet_tool_sample(
        &self,
        device: InputDeviceId,
        sample: aurea_input::TabletToolSample,
    ) -> aurea_input::TabletToolUpdate {
        aurea_input::TabletInputManager::normalize_tool_sample(
            sample,
            self.pen_settings(device),
        )
    }

    /// Claims the active physical source for a native pen.
    pub fn claim_native_tablet_source(
        &mut self,
        id: aurea_input::TabletToolId,
    ) -> Option<aurea_input::TabletToolId> {
        self.tablet.claim_active_source(id)
    }

    /// Releases the active physical source for a native pen.
    pub fn release_native_tablet_source(
        &mut self,
        id: aurea_input::TabletToolId,
    ) -> bool {
        self.tablet.release_active_source(id)
    }

    /// Checks whether a physical device owns the active native pen source.
    pub fn owns_native_tablet_source(
        &self,
        id: aurea_input::TabletToolId,
    ) -> bool {
        self.tablet.owns_active_source(id)
    }

    /// Registers physical tool identity and advertised hardware capabilities.
    pub fn register_native_tablet_tool(
        &mut self,
        id: aurea_input::TabletToolId,
        metadata: aurea_input::TabletToolMetadata,
    ) -> bool {
        self.tablet.register_native_tool(id, metadata)
    }

    /// Returns registered native tablet hardware metadata.
    pub fn native_tablet_tool_metadata(
        &self,
        id: aurea_input::TabletToolId,
    ) -> Option<aurea_input::TabletToolMetadata> {
        self.tablet.native_tool_metadata(id)
    }

    /// Stores validated native pen samples in the active AureaOS tool state.
    pub fn apply_native_tablet_sample(
        &mut self,
        id: aurea_input::TabletToolId,
        sample: aurea_input::TabletToolSample,
    ) -> Option<aurea_input::TabletToolUpdate> {
        let settings = self.pen_settings(id.device);
        self.tablet.apply_native_sample(id, sample, settings)
    }

    /// Applies native tablet-tool lifecycle through AureaOS-owned policy.
    pub fn apply_tablet_tool_transition(
        &mut self,
        id: aurea_input::TabletToolId,
        kind: aurea_desktop_api::input::InputTabletEventKind,
        button: Option<(u32, aurea_desktop_api::input::InputButtonState)>,
    ) -> aurea_input::TabletToolTransition {
        self.tablet.apply_native_transition(id, kind, button)
    }

    /// Ends all AureaOS tool sessions belonging to a removed tablet.
    pub fn remove_tablet_tools(&mut self, device: InputDeviceId) -> usize {
        self.tablet.remove_device(device)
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

    /// Provides controlled mutable access to AureaOS tablet-tool lifecycle state.
    pub(crate) fn tablet_input_mut(&mut self) -> &mut aurea_input::TabletInputManager {
        &mut self.tablet
    }

    /// Returns the connected pointing-device inventory.
    pub fn devices(&self) -> &PointingDeviceService {
        &self.devices
    }
}
