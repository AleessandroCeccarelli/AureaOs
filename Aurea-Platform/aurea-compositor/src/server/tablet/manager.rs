// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates tablet lifecycle, tool state and the ordered event queue.

use std::collections::{HashMap, HashSet, VecDeque};

use aurea_desktop_api::input::{
    InputButtonState, InputDeviceDescriptor, InputDeviceId, InputTabletToolType,
};
use aurea_input::{TabletToolId, TabletToolMetadata, TabletToolUpdate};

use super::{
    NativeTabletEvent, NativeTabletPadLifecycleEvent, NativeTabletPadManager, NativeTabletTool,
    NativeTabletToolId, TabletDeviceRegistry,
};

/// Owns the tablet-tool lifecycle and protocol event queue for AureaOS.
#[derive(Debug, Default)]
pub(crate) struct NativeTabletProtocol {
    devices: TabletDeviceRegistry,
    tools: HashMap<NativeTabletToolId, NativeTabletTool>,
    events: VecDeque<NativeTabletEvent>,
    pads: NativeTabletPadManager,
}

impl NativeTabletProtocol {
    pub fn add_device(&mut self, descriptor: InputDeviceDescriptor) {
        self.devices.register(descriptor);
    }

    pub fn has_device(&self, device: InputDeviceId) -> bool {
        self.devices.contains(device)
    }

    pub fn add_pad_device(
        &mut self,
        device: InputDeviceId,
        topology: Option<aurea_input_linux::TabletPadDescriptor>,
    ) -> bool {
        self.pads.add_device(device, topology)
    }

    pub fn tablet_pad_topology(
        &self,
        device: InputDeviceId,
    ) -> Option<&aurea_input_linux::TabletPadDescriptor> {
        self.pads.topology(device)
    }

    pub fn drain_pad_lifecycle_events(
        &mut self,
    ) -> impl Iterator<Item = NativeTabletPadLifecycleEvent> + '_ {
        self.pads.drain_lifecycle_events()
    }

    pub fn register_tool(&mut self, id: TabletToolId, metadata: TabletToolMetadata) -> bool {
        if !self
            .devices
            .descriptor(id.device)
            .is_some_and(|device| device.kind == aurea_desktop_api::input::InputDeviceKind::Tablet)
        {
            return false;
        }
        let id = NativeTabletToolId::from(id);
        if let Some(existing) = self.tools.get(&id) {
            if existing.metadata == metadata {
                return false;
            }
            let last_timestamp = existing.last_timestamp;

            // tablet-v2 descriptive events are immutable for a published tool
            // object. Retire the old identity (including held state) before
            // announcing a replacement with new hardware metadata.
            let tablet_id = TabletToolId {
                device: id.device,
                serial: id.serial,
                tool_id: id.tool_id,
            };
            self.proximity_out(tablet_id, last_timestamp);
            self.tools.remove(&id);
            self.events.push_back(NativeTabletEvent::ToolRemoved { id });
        }

        self.tools.insert(
            id,
            NativeTabletTool {
                metadata,
                in_proximity: false,
                tip_pressed: false,
                pressed_buttons: HashSet::new(),
                last_update: TabletToolUpdate::default(),
                last_timestamp: 0,
            },
        );
        self.events
            .push_back(NativeTabletEvent::ToolRegistered { id, metadata });
        true
    }

    pub fn proximity_in(&mut self, id: TabletToolId, timestamp: u64) -> bool {
        let id = NativeTabletToolId::from(id);
        let Some(tool) = self.tools.get_mut(&id) else {
            return false;
        };
        if tool.in_proximity {
            return false;
        }
        tool.in_proximity = true;
        tool.last_timestamp = timestamp;
        self.events
            .push_back(NativeTabletEvent::ProximityIn { id, timestamp });
        true
    }

    pub fn proximity_out(&mut self, id: TabletToolId, timestamp: u64) -> bool {
        let id = NativeTabletToolId::from(id);
        let Some(tool) = self.tools.get_mut(&id) else {
            return false;
        };
        if !tool.in_proximity {
            return false;
        }
        if tool.tip_pressed {
            tool.tip_pressed = false;
            self.events.push_back(NativeTabletEvent::Tip {
                id,
                timestamp,
                pressed: false,
            });
        }
        let mut buttons = tool.pressed_buttons.drain().collect::<Vec<_>>();
        buttons.sort_unstable();
        for button in buttons {
            self.events.push_back(NativeTabletEvent::Button {
                id,
                timestamp,
                button,
                state: InputButtonState::Released,
            });
        }
        tool.in_proximity = false;
        tool.last_update = TabletToolUpdate::default();
        tool.last_timestamp = timestamp;
        self.events
            .push_back(NativeTabletEvent::ProximityOut { id, timestamp });
        true
    }

    pub fn apply_sample(
        &mut self,
        id: TabletToolId,
        timestamp: u64,
        update: TabletToolUpdate,
    ) -> bool {
        let id = NativeTabletToolId::from(id);
        let Some(tool) = self.tools.get_mut(&id) else {
            return false;
        };
        if !tool.in_proximity {
            return false;
        }
        tool.last_timestamp = timestamp;
        if update.position.x.is_some() || update.position.y.is_some() {
            if let Some(x) = update.position.x {
                tool.last_update.position.x = Some(x);
            }
            if let Some(y) = update.position.y {
                tool.last_update.position.y = Some(y);
            }
            // tablet-v2 motion carries a complete coordinate pair. Retain the
            // last known component when the backend reports only one axis.
            if let (Some(x), Some(y)) = (tool.last_update.position.x, tool.last_update.position.y) {
                self.events.push_back(NativeTabletEvent::Motion {
                    id,
                    timestamp,
                    x: Some(x),
                    y: Some(y),
                });
            }
        }
        if let Some(value) = update.axes.pressure {
            tool.last_update.axes.pressure = Some(value);
            self.events.push_back(NativeTabletEvent::Pressure {
                id,
                timestamp,
                value,
            });
        }
        if let Some(value) = update.axes.distance {
            tool.last_update.axes.distance = Some(value);
            self.events.push_back(NativeTabletEvent::Distance {
                id,
                timestamp,
                value,
            });
        }
        if let Some((x, y)) = update.axes.tilt {
            tool.last_update.axes.tilt = Some((x, y));
            self.events.push_back(NativeTabletEvent::Tilt {
                id,
                timestamp,
                x,
                y,
            });
        }
        if let Some(degrees) = update.axes.rotation_degrees {
            tool.last_update.axes.rotation_degrees = Some(degrees);
            self.events.push_back(NativeTabletEvent::Rotation {
                id,
                timestamp,
                degrees,
            });
        }
        if let Some(value) = update.axes.slider {
            tool.last_update.axes.slider = Some(value);
            self.events.push_back(NativeTabletEvent::Slider {
                id,
                timestamp,
                value,
            });
        }
        if let Some((degrees, discrete)) = update.axes.wheel {
            tool.last_update.axes.wheel = Some((degrees, discrete));
            self.events.push_back(NativeTabletEvent::Wheel {
                id,
                timestamp,
                degrees,
                discrete,
            });
        }
        true
    }

    pub fn set_tip(&mut self, id: TabletToolId, timestamp: u64, pressed: bool) -> bool {
        let id = NativeTabletToolId::from(id);
        let Some(tool) = self.tools.get_mut(&id) else {
            return false;
        };
        if !tool.in_proximity || tool.tip_pressed == pressed {
            return false;
        }
        tool.tip_pressed = pressed;
        tool.last_timestamp = timestamp;
        self.events.push_back(NativeTabletEvent::Tip {
            id,
            timestamp,
            pressed,
        });
        true
    }

    pub fn set_button(
        &mut self,
        id: TabletToolId,
        timestamp: u64,
        button: u32,
        state: InputButtonState,
    ) -> bool {
        let id = NativeTabletToolId::from(id);
        let Some(tool) = self.tools.get_mut(&id) else {
            return false;
        };
        if !tool.in_proximity {
            return false;
        }
        let changed = match state {
            InputButtonState::Pressed => tool.pressed_buttons.insert(button),
            InputButtonState::Released => tool.pressed_buttons.remove(&button),
        };
        if changed {
            tool.last_timestamp = timestamp;
            self.events.push_back(NativeTabletEvent::Button {
                id,
                timestamp,
                button,
                state,
            });
        }
        changed
    }

    pub fn remove_device(&mut self, device: InputDeviceId) -> usize {
        let mut ids = self
            .tools
            .keys()
            .copied()
            .filter(|id| id.device == device)
            .collect::<Vec<_>>();
        ids.sort_by_key(|id| (id.serial, id.tool_id));
        for id in &ids {
            let tablet_id = TabletToolId {
                device: id.device,
                serial: id.serial,
                tool_id: id.tool_id,
            };
            let timestamp = self.tools.get(id).map_or(0, |tool| tool.last_timestamp);
            self.proximity_out(tablet_id, timestamp);
            self.tools.remove(id);
            self.events
                .push_back(NativeTabletEvent::ToolRemoved { id: *id });
        }
        self.devices.remove(device);
        self.pads.remove_device(device);
        ids.len()
    }

    /// Routes tablet-pad events to the dedicated pad manager.
    pub fn apply_pad_event(
        &mut self,
        device: InputDeviceId,
        event: aurea_desktop_api::input::InputTabletPadEvent,
    ) -> bool {
        self.pads.apply_pad_event(device, event)
    }

    /// Drains tablet-pad protocol events independently from pen events.
    pub fn drain_pad_events(&mut self) -> impl Iterator<Item = NativeTabletEvent> + '_ {
        self.pads.drain_events()
    }

    /// Extracts only tool lifecycle events for publication bookkeeping.
    /// Input events remain queued, in their original order, until a protocol
    /// resource dispatcher is ready to consume them.
    pub fn drain_lifecycle_events(&mut self) -> impl Iterator<Item = NativeTabletEvent> {
        let mut lifecycle = Vec::new();
        let mut retained = VecDeque::new();

        for event in self.events.drain(..) {
            if matches!(
                event,
                NativeTabletEvent::ToolRegistered { .. } | NativeTabletEvent::ToolRemoved { .. }
            ) {
                lifecycle.push(event);
            } else {
                retained.push_back(event);
            }
        }

        self.events = retained;
        lifecycle.into_iter()
    }

    pub fn drain_events(&mut self) -> impl Iterator<Item = NativeTabletEvent> + '_ {
        self.events.drain(..)
    }

    pub fn tool_type(&self, id: TabletToolId) -> Option<InputTabletToolType> {
        self.tools
            .get(&NativeTabletToolId::from(id))
            .map(|tool| tool.metadata.tool_type)
    }
}
