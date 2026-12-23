// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates tablet lifecycle, tool state and the ordered event queue.

use std::collections::{HashMap, HashSet, VecDeque};

use aurea_desktop_api::input::{
    InputButtonState, InputDeviceId, InputTabletPadEvent, InputTabletToolType,
};
use aurea_input::{TabletToolId, TabletToolMetadata, TabletToolUpdate};

use super::{NativeTabletEvent, NativeTabletTool, NativeTabletToolId};

/// Owns the tablet-tool lifecycle and protocol event queue for AureaOS.
#[derive(Debug, Default)]
pub(crate) struct NativeTabletProtocol {
    devices: HashSet<InputDeviceId>,
    tools: HashMap<NativeTabletToolId, NativeTabletTool>,
    events: VecDeque<NativeTabletEvent>,
    pad_manager: aurea_input::TabletPadManager,
}

impl NativeTabletProtocol {
    pub fn add_device(&mut self, device: InputDeviceId) {
        self.devices.insert(device);
    }

    pub fn register_tool(&mut self, id: TabletToolId, metadata: TabletToolMetadata) -> bool {
        if !self.devices.contains(&id.device) {
            return false;
        }
        let id = NativeTabletToolId::from(id);
        if let Some(tool) = self.tools.get_mut(&id) {
            if tool.metadata == metadata {
                return false;
            }
            tool.metadata = metadata;
        } else {
            self.tools.insert(id, NativeTabletTool {
                metadata,
                in_proximity: false,
                tip_pressed: false,
                pressed_buttons: HashSet::new(),
                last_update: TabletToolUpdate::default(),
            });
        }
        self.events.push_back(NativeTabletEvent::ToolRegistered { id, metadata });
        true
    }

    pub fn proximity_in(&mut self, id: TabletToolId) -> bool {
        let id = NativeTabletToolId::from(id);
        let Some(tool) = self.tools.get_mut(&id) else { return false };
        if tool.in_proximity { return false; }
        tool.in_proximity = true;
        self.events.push_back(NativeTabletEvent::ProximityIn { id });
        true
    }

    pub fn proximity_out(&mut self, id: TabletToolId) -> bool {
        let id = NativeTabletToolId::from(id);
        let Some(tool) = self.tools.get_mut(&id) else { return false };
        if !tool.in_proximity { return false; }
        if tool.tip_pressed {
            tool.tip_pressed = false;
            self.events.push_back(NativeTabletEvent::Tip { id, pressed: false });
        }
        let buttons = tool.pressed_buttons.drain().collect::<Vec<_>>();
        for button in buttons {
            self.events.push_back(NativeTabletEvent::Button {
                id, button, state: InputButtonState::Released,
            });
        }
        tool.in_proximity = false;
        tool.last_update = TabletToolUpdate::default();
        self.events.push_back(NativeTabletEvent::ProximityOut { id });
        true
    }

    pub fn apply_sample(&mut self, id: TabletToolId, update: TabletToolUpdate) -> bool {
        let id = NativeTabletToolId::from(id);
        let Some(tool) = self.tools.get_mut(&id) else { return false };
        if !tool.in_proximity { return false; }
        if update.position.x.is_some() || update.position.y.is_some() {
            if let Some(x) = update.position.x { tool.last_update.position.x = Some(x); }
            if let Some(y) = update.position.y { tool.last_update.position.y = Some(y); }
            self.events.push_back(NativeTabletEvent::Motion {
                id, x: update.position.x, y: update.position.y,
            });
        }
        if let Some(value) = update.axes.pressure {
            tool.last_update.axes.pressure = Some(value);
            self.events.push_back(NativeTabletEvent::Pressure { id, value });
        }
        if let Some(value) = update.axes.distance {
            tool.last_update.axes.distance = Some(value);
            self.events.push_back(NativeTabletEvent::Distance { id, value });
        }
        if let Some((x, y)) = update.axes.tilt {
            tool.last_update.axes.tilt = Some((x, y));
            self.events.push_back(NativeTabletEvent::Tilt { id, x, y });
        }
        if let Some(degrees) = update.axes.rotation_degrees {
            tool.last_update.axes.rotation_degrees = Some(degrees);
            self.events.push_back(NativeTabletEvent::Rotation { id, degrees });
        }
        if let Some(value) = update.axes.slider {
            tool.last_update.axes.slider = Some(value);
            self.events.push_back(NativeTabletEvent::Slider { id, value });
        }
        if let Some((degrees, discrete)) = update.axes.wheel {
            tool.last_update.axes.wheel = Some((degrees, discrete));
            self.events.push_back(NativeTabletEvent::Wheel { id, degrees, discrete });
        }
        true
    }

    pub fn set_tip(&mut self, id: TabletToolId, pressed: bool) -> bool {
        let id = NativeTabletToolId::from(id);
        let Some(tool) = self.tools.get_mut(&id) else { return false };
        if !tool.in_proximity || tool.tip_pressed == pressed { return false; }
        tool.tip_pressed = pressed;
        self.events.push_back(NativeTabletEvent::Tip { id, pressed });
        true
    }

    pub fn set_button(&mut self, id: TabletToolId, button: u32, state: InputButtonState) -> bool {
        let id = NativeTabletToolId::from(id);
        let Some(tool) = self.tools.get_mut(&id) else { return false };
        if !tool.in_proximity { return false; }
        let changed = match state {
            InputButtonState::Pressed => tool.pressed_buttons.insert(button),
            InputButtonState::Released => tool.pressed_buttons.remove(&button),
        };
        if changed {
            self.events.push_back(NativeTabletEvent::Button { id, button, state });
        }
        changed
    }

    pub fn remove_device(&mut self, device: InputDeviceId) -> usize {
        let ids = self.tools.keys().copied()
            .filter(|id| id.device == device)
            .collect::<Vec<_>>();
        for id in &ids {
            let tablet_id = TabletToolId { device: id.device, serial: id.serial, tool_id: id.tool_id };
            self.proximity_out(tablet_id);
            self.tools.remove(id);
            self.events.push_back(NativeTabletEvent::ToolRemoved { id: *id });
        }
        self.devices.remove(&device);
        self.pad_manager.remove_device(device);
        ids.len()
    }

    /// Validates and records tablet-pad controls using AureaOS-owned state.
    pub fn apply_pad_event(&mut self, device: InputDeviceId, event: InputTabletPadEvent) -> bool {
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

    pub fn drain_events(&mut self) -> impl Iterator<Item = NativeTabletEvent> + '_ {
        self.events.drain(..)
    }

    pub fn tool_type(&self, id: TabletToolId) -> Option<InputTabletToolType> {
        self.tools.get(&NativeTabletToolId::from(id)).map(|tool| tool.metadata.tool_type)
    }
}

