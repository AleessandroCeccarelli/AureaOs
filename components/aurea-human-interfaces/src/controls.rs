// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Semantic controls shared by first-party AureaOS interfaces.

use crate::geometry::Rect;

pub mod text;

/// Stable identity for one control within its owning view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ControlId(pub u64);

/// Semantic role exposed to keyboard navigation and accessibility adapters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControlRole {
    Window,
    Group,
    Label,
    Button,
    RadioGroup,
    RadioOption,
    Checkbox,
    Slider,
    TextField,
    List,
    ListItem,
}

/// Interaction state independent of any renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ControlState {
    pub enabled: bool,
    pub focused: bool,
    pub pressed: bool,
    pub selected: bool,
}

impl ControlState {
    pub const fn enabled() -> Self {
        Self {
            enabled: true,
            focused: false,
            pressed: false,
            selected: false,
        }
    }
}

/// Stable keyboard traversal order assigned by the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FocusOrder(pub u16);

/// A semantic widget node consumed by layout, input and rendering adapters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Widget {
    pub id: ControlId,
    pub role: ControlRole,
    pub label: String,
    pub description: Option<String>,
    pub bounds: Rect,
    pub state: ControlState,
    pub focus_order: Option<FocusOrder>,
}

impl Widget {
    pub fn new(id: ControlId, role: ControlRole, label: impl Into<String>, bounds: Rect) -> Self {
        Self {
            id,
            role,
            label: label.into(),
            description: None,
            bounds,
            state: ControlState::enabled(),
            focus_order: None,
        }
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn with_focus_order(mut self, order: u16) -> Self {
        self.focus_order = Some(FocusOrder(order));
        self
    }

    pub fn is_actionable(&self) -> bool {
        self.state.enabled
            && matches!(
                self.role,
                ControlRole::Button
                    | ControlRole::RadioOption
                    | ControlRole::Checkbox
                    | ControlRole::Slider
                    | ControlRole::TextField
                    | ControlRole::ListItem
            )
    }
}
