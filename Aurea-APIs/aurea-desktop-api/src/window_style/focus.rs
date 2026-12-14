// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Keyboard-focus outline policy.

use super::metrics;
use crate::appearance::SemanticColorRole;

/// Shared focus treatment. Focus is a state, not a hover decoration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowFocusStyle {
    pub enabled: bool,
    pub color: SemanticColorRole,
    pub border_width: f32,
    pub corner_radius: f32,
    /// Adds a high-contrast outer keyline without changing keyboard focus.
    pub high_contrast_keyline: bool,
}

impl Default for WindowFocusStyle {
    fn default() -> Self {
        Self {
            enabled: true,
            color: SemanticColorRole::Focus,
            border_width: metrics::FOCUS_BORDER_WIDTH as f32,
            corner_radius: metrics::FOCUS_CORNER_RADIUS as f32,
            high_contrast_keyline: true,
        }
    }
}
