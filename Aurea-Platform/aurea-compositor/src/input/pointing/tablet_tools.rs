// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Physical ownership and active-source arbitration for tablet tools.

use std::collections::{HashMap, HashSet};

use aurea_desktop_api::input::{InputDeviceId, InputTabletToolType};
use smithay::backend::input::{TabletToolCapabilities, TabletToolDescriptor, TabletToolType};

/// AureaOS-owned physical identity and capability snapshot for a tablet tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AureaTabletToolDescriptor {
    pub tool_type: InputTabletToolType,
    pub hardware_serial: u64,
    pub hardware_id_wacom: u64,
    pub has_pressure: bool,
    pub has_tilt: bool,
}

impl From<&TabletToolDescriptor> for AureaTabletToolDescriptor {
    fn from(value: &TabletToolDescriptor) -> Self {
        let tool_type = match value.tool_type {
            TabletToolType::Pen => InputTabletToolType::Pen,
            TabletToolType::Eraser => InputTabletToolType::Eraser,
            TabletToolType::Brush => InputTabletToolType::Brush,
            TabletToolType::Pencil => InputTabletToolType::Pencil,
            TabletToolType::Airbrush => InputTabletToolType::Airbrush,
            TabletToolType::Mouse => InputTabletToolType::Mouse,
            TabletToolType::Lens => InputTabletToolType::Lens,
            TabletToolType::Totem => InputTabletToolType::Totem,
        };
        Self {
            tool_type,
            hardware_serial: value.hardware_serial,
            hardware_id_wacom: value.hardware_id_wacom,
            has_pressure: value.capabilities.contains(TabletToolCapabilities::PRESSURE),
            has_tilt: value.capabilities.contains(TabletToolCapabilities::TILT),
        }
    }
}

impl AureaTabletToolDescriptor {
    /// Rebuilds the Smithay adapter value only at the Wayland boundary.
    pub fn to_smithay(self) -> Option<TabletToolDescriptor> {
        let tool_type = match self.tool_type {
            InputTabletToolType::Pen => TabletToolType::Pen,
            InputTabletToolType::Eraser => TabletToolType::Eraser,
            InputTabletToolType::Brush => TabletToolType::Brush,
            InputTabletToolType::Pencil => TabletToolType::Pencil,
            InputTabletToolType::Airbrush => TabletToolType::Airbrush,
            InputTabletToolType::Mouse => TabletToolType::Mouse,
            InputTabletToolType::Lens => TabletToolType::Lens,
            InputTabletToolType::Totem => TabletToolType::Totem,
            InputTabletToolType::Unknown => return None,
        };
        let mut capabilities = TabletToolCapabilities::empty();
        if self.has_pressure {
            capabilities |= TabletToolCapabilities::PRESSURE;
        }
        if self.has_tilt {
            capabilities |= TabletToolCapabilities::TILT;
        }
        Some(TabletToolDescriptor {
            tool_type,
            hardware_serial: self.hardware_serial,
            hardware_id_wacom: self.hardware_id_wacom,
            capabilities,
        })
    }
}

/// Result of removing one physical tablet from the tool registry.
#[derive(Debug)]
pub struct RemovedTabletTool {
    pub descriptor: AureaAureaTabletToolDescriptor,
    /// Last event time when this tablet owned the active proximity session.
    pub active_time: Option<u32>,
    /// Stable coordinator sequence for the removed physical tool.
    pub sequence_id: u64,
    pub still_owned: bool,
    /// Barrel buttons that were still held when the physical tablet disappeared.
    pub pressed_buttons: Vec<u32>,
}

/// Tracks physical tablet ownership separately from the active pen source.
///
/// A uniquely identified pen may be used on multiple tablets over time, but
/// only one physical tablet can be the active source for that pen at a time.
#[derive(Debug, Default)]
pub struct TabletToolRegistry {
    owners: HashMap<InputDeviceId, HashSet<AureaAureaTabletToolDescriptor>>,
    active: HashMap<AureaAureaTabletToolDescriptor, (InputDeviceId, u32)>,
    /// Device-local coordinator identities, stable for each observed tool.
    sequence_ids: HashMap<(InputDeviceId, AureaAureaTabletToolDescriptor), u64>,
    next_sequence: u64,
    /// Barrel buttons currently held by each physical tool source.
    pressed_buttons: HashMap<(InputDeviceId, AureaTabletToolDescriptor), HashSet<u32>>,
    /// Whether the pen tip is physically held for each tool source.
    pressed_tips: HashSet<(InputDeviceId, AureaTabletToolDescriptor)>,
    /// Last calibrated desktop position reported by each active physical tool.
    locations: HashMap<(InputDeviceId, AureaTabletToolDescriptor), (f64, f64)>,
}

impl TabletToolRegistry {
    /// Records that a physical tablet has reported this tool.
    pub fn observe(&mut self, device: InputDeviceId, tool: AureaAureaTabletToolDescriptor) {
        self.owners.entry(device).or_default().insert(tool.clone());
        self.sequence_id(device, &tool);
    }

    /// Returns a stable coordinator sequence for this physical tool/device pair.
    pub fn sequence_id(&mut self, device: InputDeviceId, tool: &AureaTabletToolDescriptor) -> u64 {
        if let Some(sequence) = self.sequence_ids.get(&(device, tool.clone())) {
            return *sequence;
        }
        self.next_sequence = self.next_sequence.wrapping_add(1).max(1);
        let sequence = self.next_sequence;
        self.sequence_ids.insert((device, tool.clone()), sequence);
        sequence
    }

    /// Makes this physical tablet the active source for a tool.
    ///
    /// Returns the previous active source, if another tablet owned the tool.
    pub fn activate(
        &mut self,
        device: InputDeviceId,
        tool: AureaTabletToolDescriptor,
        time: u32,
    ) -> Option<(InputDeviceId, u32)> {
        self.observe(device, tool.clone());
        let previous = self.active.insert(tool, (device, time));
        previous.filter(|(previous_device, _)| *previous_device != device)
    }

    /// Checks whether the tool belongs to the physical tablet.
    pub fn is_owned_by(&self, device: InputDeviceId, tool: &AureaTabletToolDescriptor) -> bool {
        self.owners
            .get(&device)
            .is_some_and(|tools| tools.contains(tool))
    }

    /// Checks whether the tablet currently owns the tool's active proximity.
    pub fn is_active_on(&self, device: InputDeviceId, tool: &AureaTabletToolDescriptor) -> bool {
        self.active
            .get(tool)
            .is_some_and(|(active_device, _)| *active_device == device)
    }

    /// Updates the last event timestamp for the active physical source.
    pub fn update_time(
        &mut self,
        device: InputDeviceId,
        tool: &AureaTabletToolDescriptor,
        time: u32,
    ) -> bool {
        let Some((active_device, last_time)) = self.active.get_mut(tool) else {
            return false;
        };
        if *active_device != device {
            return false;
        }
        *last_time = time;
        true
    }

    /// Ends proximity only when the caller is the active physical source.
    pub fn deactivate(
        &mut self,
        device: InputDeviceId,
        tool: &AureaTabletToolDescriptor,
    ) -> Option<u32> {
        if !self.is_active_on(device, tool) {
            return None;
        }
        self.active.remove(tool).map(|(_, time)| time)
    }

    /// Stores the last calibrated position for semantic barrel-button actions.
    pub fn update_location(
        &mut self,
        device: InputDeviceId,
        tool: &AureaTabletToolDescriptor,
        location: (f64, f64),
    ) {
        self.locations.insert((device, tool.clone()), location);
    }

    /// Returns the last calibrated position for one physical tool.
    pub fn location(
        &self,
        device: InputDeviceId,
        tool: &AureaTabletToolDescriptor,
    ) -> Option<(f64, f64)> {
        self.locations.get(&(device, tool.clone())).copied()
    }

    /// Invalidates the cached desktop position when output mapping is unavailable.
    ///
    /// A later barrel-button event must never act on an older position after
    /// calibration or monitor geometry temporarily stops producing coordinates.
    pub fn clear_location(&mut self, device: InputDeviceId, tool: &AureaTabletToolDescriptor) {
        self.locations.remove(&(device, tool.clone()));
    }

    /// Records a pen-tip transition and returns whether the state changed.
    ///
    /// Duplicate Down/Up events are ignored so native protocol state and
    /// semantic contact ownership cannot be opened or closed twice.
    pub fn set_tip_pressed(
        &mut self,
        device: InputDeviceId,
        tool: &AureaTabletToolDescriptor,
        pressed: bool,
    ) -> bool {
        let key = (device, tool.clone());
        if pressed {
            self.pressed_tips.insert(key)
        } else {
            self.pressed_tips.remove(&key)
        }
    }

    /// Records a barrel-button transition and returns whether the state changed.
    pub fn set_button_pressed(
        &mut self,
        device: InputDeviceId,
        tool: &AureaTabletToolDescriptor,
        button: u32,
        pressed: bool,
    ) -> bool {
        let key = (device, tool.clone());
        if pressed {
            self.pressed_buttons.entry(key).or_default().insert(button)
        } else {
            let Some(buttons) = self.pressed_buttons.get_mut(&key) else {
                return false;
            };
            let changed = buttons.remove(&button);
            if buttons.is_empty() {
                self.pressed_buttons.remove(&key);
            }
            changed
        }
    }

    /// Takes all held barrel buttons for a physical tool during cancellation.
    pub fn take_pressed_buttons(
        &mut self,
        device: InputDeviceId,
        tool: &AureaTabletToolDescriptor,
    ) -> Vec<u32> {
        self.pressed_buttons
            .remove(&(device, tool.clone()))
            .unwrap_or_default()
            .into_iter()
            .collect()
    }

    /// Removes one tablet and reports whether each tool is still used elsewhere.
    pub fn remove_device(&mut self, device: InputDeviceId) -> Vec<RemovedTabletTool> {
        let tools = self.owners.remove(&device).unwrap_or_default();
        tools
            .into_iter()
            .map(|descriptor| {
                let sequence_id = self
                    .sequence_ids
                    .remove(&(device, descriptor.clone()))
                    .unwrap_or_default();
                let active_time = self.deactivate(device, &descriptor);
                self.locations.remove(&(device, descriptor.clone()));
                let pressed_buttons = self
                    .pressed_buttons
                    .remove(&(device, descriptor.clone()))
                    .unwrap_or_default()
                    .into_iter()
                    .collect();
                self.pressed_tips.remove(&(device, descriptor.clone()));
                let still_owned = self
                    .owners
                    .values()
                    .any(|owned| owned.contains(&descriptor));
                RemovedTabletTool {
                    descriptor,
                    active_time,
                    sequence_id,
                    still_owned,
                    pressed_buttons,
                }
            })
            .collect()
    }

    /// Returns active tools currently sourced by one physical tablet.
    ///
    /// The descriptors are copied so callers can close native Wayland
    /// proximity before changing the registry's active-source state.
    pub fn active_tools_for_device(
        &self,
        device: InputDeviceId,
    ) -> Vec<(AureaAureaTabletToolDescriptor, u32)> {
        self.active
            .iter()
            .filter_map(|(descriptor, (active_device, time))| {
                (*active_device == device).then_some((descriptor.clone(), *time))
            })
            .collect()
    }

    /// Clears all physical ownership and active tool sessions.
    pub fn clear(&mut self) {
        self.owners.clear();
        self.active.clear();
        self.sequence_ids.clear();
        self.pressed_buttons.clear();
        self.pressed_tips.clear();
        self.locations.clear();
        self.next_sequence = 0;
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/tablet_tools_tests.rs"]
mod tests;
