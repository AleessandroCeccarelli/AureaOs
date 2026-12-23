// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned tablet protocol state.
//!
//! This module is deliberately independent from renderer, input-provider and
//! third-party compositor abstractions. It owns the protocol-facing identity,
//! lifecycle and ordered event stream for physical tablet tools.

use std::collections::{HashMap, HashSet, VecDeque};

use aurea_desktop_api::input::{
    InputButtonState, InputDeviceId, InputTabletPadAxisSource, InputTabletPadEvent, InputTabletToolType,
};
use aurea_input::{TabletToolId, TabletToolMetadata, TabletToolUpdate};

/// Stable protocol-facing identity of one physical tablet tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct NativeTabletToolId {
    pub device: InputDeviceId,
    pub serial: u64,
    pub tool_id: u64,
}

impl From<TabletToolId> for NativeTabletToolId {
    fn from(value: TabletToolId) -> Self {
        Self { device: value.device, serial: value.serial, tool_id: value.tool_id }
    }
}

/// Ordered events emitted by AureaOS tablet protocol state.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NativeTabletEvent {
    ToolRegistered { id: NativeTabletToolId, metadata: TabletToolMetadata },
    ProximityIn { id: NativeTabletToolId },
    ProximityOut { id: NativeTabletToolId },
    Motion { id: NativeTabletToolId, x: Option<f64>, y: Option<f64> },
    Pressure { id: NativeTabletToolId, value: f64 },
    Distance { id: NativeTabletToolId, value: f64 },
    Tilt { id: NativeTabletToolId, x: f64, y: f64 },
    Rotation { id: NativeTabletToolId, degrees: f64 },
    Slider { id: NativeTabletToolId, value: f64 },
    Wheel { id: NativeTabletToolId, degrees: f64, discrete: f64 },
    Tip { id: NativeTabletToolId, pressed: bool },
    Button { id: NativeTabletToolId, button: u32, state: InputButtonState },
    PadButton { device: InputDeviceId, timestamp: u64, button: u32, state: InputButtonState, mode: u32 },
    PadKey { device: InputDeviceId, timestamp: u64, key_code: u32, state: InputButtonState },
    PadRing { device: InputDeviceId, timestamp: u64, ring: u32, position_degrees: f64, source: InputTabletPadAxisSource, mode: u32 },
    PadStrip { device: InputDeviceId, timestamp: u64, strip: u32, position: f64, source: InputTabletPadAxisSource, mode: u32 },
    ToolRemoved { id: NativeTabletToolId },
}

/// State retained for one advertised physical tool.
#[derive(Debug, Clone)]
struct NativeTabletTool {
    metadata: TabletToolMetadata,
    in_proximity: bool,
    tip_pressed: bool,
    pressed_buttons: HashSet<u32>,
    last_update: TabletToolUpdate,
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_desktop_api::input::InputTabletToolType;

    fn metadata() -> TabletToolMetadata {
        TabletToolMetadata {
            tool_type: InputTabletToolType::Pen,
            hardware_serial: 100,
            hardware_id_wacom: 200,
            has_pressure: true,
            has_tilt: true,
        }
    }

    fn tool(device: u64) -> TabletToolId {
        TabletToolId { device: InputDeviceId(device), serial: 100, tool_id: 1 }
    }

    #[test]
    fn native_protocol_requires_device_registration_and_tracks_proximity() {
        let mut protocol = NativeTabletProtocol::default();
        let id = tool(1);
        assert!(!protocol.register_tool(id, metadata()));
        protocol.add_device(id.device);
        assert!(protocol.register_tool(id, metadata()));
        assert!(protocol.proximity_in(id));
        assert!(!protocol.proximity_in(id));
        assert!(protocol.proximity_out(id));
        assert!(!protocol.proximity_out(id));
        let events = protocol.drain_events().collect::<Vec<_>>();
        assert!(matches!(events[0], NativeTabletEvent::ToolRegistered { .. }));
        assert!(matches!(events[1], NativeTabletEvent::ProximityIn { .. }));
        assert!(matches!(events[2], NativeTabletEvent::ProximityOut { .. }));
    }

    #[test]
    fn native_protocol_releases_tip_and_buttons_before_proximity_exit() {
        let mut protocol = NativeTabletProtocol::default();
        let id = tool(2);
        protocol.add_device(id.device);
        protocol.register_tool(id, metadata());
        protocol.proximity_in(id);
        assert!(protocol.set_tip(id, true));
        assert!(protocol.set_button(id, 3, InputButtonState::Pressed));
        assert!(protocol.proximity_out(id));
        let events = protocol.drain_events().collect::<Vec<_>>();
        let tail = &events[events.len() - 3..];
        assert!(matches!(tail[0], NativeTabletEvent::Tip { pressed: false, .. }));
        assert!(matches!(tail[1], NativeTabletEvent::Button { state: InputButtonState::Released, .. }));
        assert!(matches!(tail[2], NativeTabletEvent::ProximityOut { .. }));
    }

    #[test]
    fn native_protocol_validates_and_queues_pad_events() {
        let mut protocol = NativeTabletProtocol::default();
        let device = InputDeviceId(9);
        protocol.add_device(device);
        let accepted = protocol.apply_pad_event(device, InputTabletPadEvent::Ring {
            timestamp: aurea_desktop_api::input::InputEventTimestampMicros(10),
            ring: 0,
            position_degrees: 90.0,
            source: aurea_desktop_api::input::InputTabletPadAxisSource::Finger,
            mode: 0,
        });
        assert!(accepted);
        let invalid = protocol.apply_pad_event(device, InputTabletPadEvent::Strip {
            timestamp: aurea_desktop_api::input::InputEventTimestampMicros(11),
            strip: 0,
            position: f64::NAN,
            source: aurea_desktop_api::input::InputTabletPadAxisSource::Finger,
            mode: 0,
        });
        assert!(!invalid);
        assert!(matches!(
            protocol.drain_events().next(),
            Some(NativeTabletEvent::PadRing { position_degrees: 90.0, .. })
        ));
    }

    #[test]
    fn native_protocol_preserves_semantic_pad_keys() {
        let mut protocol = NativeTabletProtocol::default();
        let device = InputDeviceId(19);
        protocol.add_device(device);
        let accepted = protocol.apply_pad_event(device, InputTabletPadEvent::Key {
            timestamp: aurea_desktop_api::input::InputEventTimestampMicros(42),
            key_code: 0x1008,
            state: InputButtonState::Pressed,
        });
        assert!(accepted);
        assert!(matches!(
            protocol.drain_events().next(),
            Some(NativeTabletEvent::PadKey {
                timestamp: 42,
                key_code: 0x1008,
                state: InputButtonState::Pressed,
                ..
            })
        ));
    }

    #[test]
    fn native_protocol_removal_cleans_only_the_disconnected_device() {
        let mut protocol = NativeTabletProtocol::default();
        let first = tool(3);
        let second = tool(4);
        protocol.add_device(first.device);
        protocol.add_device(second.device);
        protocol.register_tool(first, metadata());
        protocol.register_tool(second, metadata());
        assert_eq!(protocol.remove_device(first.device), 1);
        assert_eq!(protocol.tool_type(first), None);
        assert_eq!(protocol.tool_type(second), Some(InputTabletToolType::Pen));
    }
}

