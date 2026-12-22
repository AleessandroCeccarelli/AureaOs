// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Input Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral ownership and lifecycle policy for tablet tools.

use std::collections::{HashMap, HashSet};

use aurea_desktop_api::input::InputDeviceId;

/// Stable identity of one physical tool reported by a tablet device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TabletToolId {
    pub device: InputDeviceId,
    pub serial: u64,
    pub tool_id: u64,
}

/// State transitions accepted by the tablet policy manager.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabletToolTransition {
    EnteredProximity,
    LeftProximity,
    TipPressed,
    TipReleased,
    ButtonPressed,
    ButtonReleased,
    Unchanged,
    Rejected,
}

#[derive(Debug, Default)]
struct ToolState {
    in_proximity: bool,
    tip_pressed: bool,
    pressed_buttons: HashSet<u32>,
}

/// Owns tablet-tool lifecycle independently of libinput and Wayland.
///
/// The compositor remains responsible for translating accepted transitions
/// to the Wayland tablet protocol. Duplicate transitions are suppressed here,
/// so protocol state and AureaOS interaction state cannot drift apart.
#[derive(Debug, Default)]
pub struct TabletInputManager {
    tools: HashMap<TabletToolId, ToolState>,
}

impl TabletInputManager {
    /// Records proximity entry for a physical tool.
    pub fn proximity_in(&mut self, id: TabletToolId) -> TabletToolTransition {
        let state = self.tools.entry(id).or_default();
        if state.in_proximity {
            return TabletToolTransition::Unchanged;
        }
        state.in_proximity = true;
        TabletToolTransition::EnteredProximity
    }

    /// Ends proximity and atomically clears held tip and barrel buttons.
    pub fn proximity_out(&mut self, id: TabletToolId) -> TabletToolTransition {
        let Some(state) = self.tools.get_mut(&id) else {
            return TabletToolTransition::Rejected;
        };
        if !state.in_proximity {
            return TabletToolTransition::Unchanged;
        }
        state.in_proximity = false;
        state.tip_pressed = false;
        state.pressed_buttons.clear();
        TabletToolTransition::LeftProximity
    }

    /// Applies a physical tip transition only during active proximity.
    pub fn set_tip(&mut self, id: TabletToolId, pressed: bool) -> TabletToolTransition {
        let Some(state) = self.tools.get_mut(&id) else {
            return TabletToolTransition::Rejected;
        };
        if !state.in_proximity {
            return TabletToolTransition::Rejected;
        }
        if state.tip_pressed == pressed {
            return TabletToolTransition::Unchanged;
        }
        state.tip_pressed = pressed;
        if pressed {
            TabletToolTransition::TipPressed
        } else {
            TabletToolTransition::TipReleased
        }
    }

    /// Applies a physical barrel-button transition during active proximity.
    pub fn set_button(
        &mut self,
        id: TabletToolId,
        button: u32,
        pressed: bool,
    ) -> TabletToolTransition {
        let Some(state) = self.tools.get_mut(&id) else {
            return TabletToolTransition::Rejected;
        };
        if !state.in_proximity {
            return TabletToolTransition::Rejected;
        }
        let changed = if pressed {
            state.pressed_buttons.insert(button)
        } else {
            state.pressed_buttons.remove(&button)
        };
        if !changed {
            return TabletToolTransition::Unchanged;
        }
        if pressed {
            TabletToolTransition::ButtonPressed
        } else {
            TabletToolTransition::ButtonReleased
        }
    }

    /// Removes every tool belonging to a disconnected physical tablet.
    pub fn remove_device(&mut self, device: InputDeviceId) -> usize {
        let before = self.tools.len();
        self.tools.retain(|id, _| id.device != device);
        before - self.tools.len()
    }

    /// Returns whether a tool is currently in proximity.
    pub fn is_in_proximity(&self, id: TabletToolId) -> bool {
        self.tools.get(&id).is_some_and(|state| state.in_proximity)
    }

    /// Returns the number of registered physical tools.
    pub fn tool_count(&self) -> usize {
        self.tools.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(device: u64) -> TabletToolId {
        TabletToolId { device: InputDeviceId(device), serial: 42, tool_id: 7 }
    }

    #[test]
    fn suppresses_duplicate_proximity_and_tip_transitions() {
        let mut manager = TabletInputManager::default();
        let id = tool(1);
        assert_eq!(manager.proximity_in(id), TabletToolTransition::EnteredProximity);
        assert_eq!(manager.proximity_in(id), TabletToolTransition::Unchanged);
        assert_eq!(manager.set_tip(id, true), TabletToolTransition::TipPressed);
        assert_eq!(manager.set_tip(id, true), TabletToolTransition::Unchanged);
        assert_eq!(manager.set_tip(id, false), TabletToolTransition::TipReleased);
    }

    #[test]
    fn rejects_tip_and_button_events_outside_proximity() {
        let mut manager = TabletInputManager::default();
        let id = tool(1);
        assert_eq!(manager.set_tip(id, true), TabletToolTransition::Rejected);
        assert_eq!(manager.set_button(id, 0, true), TabletToolTransition::Rejected);
    }

    #[test]
    fn proximity_out_clears_held_tip_and_buttons() {
        let mut manager = TabletInputManager::default();
        let id = tool(1);
        manager.proximity_in(id);
        manager.set_tip(id, true);
        manager.set_button(id, 0, true);
        assert_eq!(manager.proximity_out(id), TabletToolTransition::LeftProximity);
        assert_eq!(manager.set_tip(id, false), TabletToolTransition::Rejected);
        assert_eq!(manager.set_button(id, 0, false), TabletToolTransition::Rejected);
        assert!(!manager.is_in_proximity(id));
    }

    #[test]
    fn disconnect_removes_only_the_selected_tablet_tools() {
        let mut manager = TabletInputManager::default();
        manager.proximity_in(tool(1));
        manager.proximity_in(tool(2));
        assert_eq!(manager.remove_device(InputDeviceId(1)), 1);
        assert_eq!(manager.tool_count(), 1);
        assert!(manager.is_in_proximity(tool(2)));
    }
}
