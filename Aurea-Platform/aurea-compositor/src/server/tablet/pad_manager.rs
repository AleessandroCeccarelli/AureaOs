// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns tablet-pad validation, mode transitions and ordered pad events.

use std::collections::VecDeque;

use aurea_desktop_api::input::{InputDeviceId, InputTabletPadEvent};

use super::NativeTabletEvent;

/// Owns the state of physical tablet pads independently from pen tools.
#[derive(Debug, Default)]
pub(crate) struct NativeTabletPadManager {
    devices: std::collections::HashSet<InputDeviceId>,
    manager: aurea_input::TabletPadManager,
    events: VecDeque<NativeTabletEvent>,
}

impl NativeTabletPadManager {
    pub(crate) fn add_device(&mut self, device: InputDeviceId) {
        self.devices.insert(device);
    }

    pub(crate) fn remove_device(&mut self, device: InputDeviceId) -> bool {
        self.devices.remove(&device);
        self.manager.remove_device(device)
    }

    /// Validates and records tablet-pad controls using AureaOS-owned state.
    pub(crate) fn apply_pad_event(&mut self, device: InputDeviceId, event: InputTabletPadEvent) -> bool {
        if !self.devices.contains(&device) { return false; }
        let Some(event) = aurea_input::TabletInputManager::normalize_pad_event(event) else {
            return false;
        };
        if let InputTabletPadEvent::Key { timestamp, key_code, state } = event {
            self.events.push_back(NativeTabletEvent::PadKey {
                device, timestamp: timestamp.0, key_code, state,
            });
            return true;
        }
        let transition = self.pad_manager.apply(device, event);
        if matches!(transition, aurea_input::TabletPadTransition::Unchanged) { return false; }
        match event {
            InputTabletPadEvent::Key { .. } => unreachable!("semantic pad keys are queued above"),
            InputTabletPadEvent::Button { timestamp, button, state, mode } =>
                self.events.push_back(NativeTabletEvent::PadButton { device, timestamp: timestamp.0, button, state, mode }),
            InputTabletPadEvent::Ring { timestamp, ring, position_degrees, source, mode } =>
                self.events.push_back(NativeTabletEvent::PadRing { device, timestamp: timestamp.0, ring, position_degrees, source, mode }),
            InputTabletPadEvent::Strip { timestamp, strip, position, source, mode } =>
                self.events.push_back(NativeTabletEvent::PadStrip { device, timestamp: timestamp.0, strip, position, source, mode }),
        }
        true
    }


}
