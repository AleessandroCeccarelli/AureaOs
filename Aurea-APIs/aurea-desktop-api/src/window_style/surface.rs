// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Window surface shape, border and backdrop material hints.

use crate::appearance::{FormRole, SemanticColorRole};
use super::{metrics, shadow::{WindowElevation, WindowShadowStyle}};

/// Surface shape and border rules shared by system and application surfaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowSurfaceStyle {
    pub form_role: FormRole,
    pub corner_radius: f32,
    pub border_width: f32,
    pub border_color: SemanticColorRole,
    pub surface_color: SemanticColorRole,
    /// Requested backdrop blur radius in logical pixels; zero disables sampling.
    pub backdrop_blur_px: f32,
    /// Requested backdrop saturation percentage (100 means unchanged).
    pub saturation_percent: f32,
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
            backdrop_blur_px: 0.0,
            saturation_percent: 100.0,
            shadow: WindowShadowStyle::for_elevation(WindowElevation::Window),
        }
    }
}
