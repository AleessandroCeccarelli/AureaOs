// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Geometry and interaction state for the oversized Aurea launcher mark.

use aurea_human_interfaces::{ControlId, ControlRole, Rect, Widget};

/// Launcher mark placement within the dock surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LauncherMark {
    /// Rendered mark height in logical pixels.
    pub height: u16,
    /// Amount by which the mark extends beyond the dock surface.
    pub overhang: u16,
    /// Whether the mark currently has keyboard focus.
    focused: bool,
}

impl LauncherMark {
    pub const fn new(height: u16, overhang: u16) -> Self {
        Self {
            height,
            overhang,
            focused: false,
        }
    }

    pub const fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    /// Build the launcher as a shared, accessible Human Interfaces button.
    pub fn button_widget(&self, id: ControlId, bounds: Rect) -> Widget {
        let mut widget = Widget::new(id, ControlRole::Button, "Apri launcher", bounds);
        widget.state.focused = self.focused;
        widget
    }

    /// Returns the extra vertical space required above the dock surface.
    pub const fn protrusion(&self) -> u16 {
        self.overhang
    }
}

impl Default for LauncherMark {
    fn default() -> Self {
        Self::new(88, 10)
    }
}

#[cfg(test)]
mod tests {
    use super::LauncherMark;
    use aurea_human_interfaces::{ControlId, ControlRole, Rect};

    #[test]
    fn mark_exposes_its_overhang_and_focus_state() {
        let mut mark = LauncherMark::default();
        assert_eq!(mark.height, 88);
        assert_eq!(mark.protrusion(), 10);
        assert!(!mark.is_focused());
        mark.set_focused(true);
        assert!(mark.is_focused());
        let button = mark.button_widget(ControlId(1), Rect::new(0, 0, 64, 64));
        assert_eq!(button.role, ControlRole::Button);
        assert!(button.state.focused);
    }
}
