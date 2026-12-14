// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Window surface geometry, border and elevation.

use super::{
    metrics,
    shadow::{WindowElevation, WindowShadowStyle},
};
use crate::appearance::{FormRole, SemanticColorRole};

/// Surface shape and border rules shared by system and application surfaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowSurfaceStyle {
    pub form_role: FormRole,
    pub corner_radius: f32,
    pub border_width: f32,
    pub border_color: SemanticColorRole,
    pub surface_color: SemanticColorRole,
    pub shadow: WindowShadowStyle,
}

impl Default for WindowSurfaceStyle {
    fn default() -> Self {
        Self {
            form_role: FormRole::Window,
            corner_radius: metrics::WINDOW_RADIUS as f32,
            border_width: metrics::WINDOW_BORDER_WIDTH as f32,
            border_color: SemanticColorRole::SubtleBorder,
            surface_color: SemanticColorRole::WindowSurface,
            shadow: WindowShadowStyle::for_elevation(WindowElevation::Window),
        }
    }
}
