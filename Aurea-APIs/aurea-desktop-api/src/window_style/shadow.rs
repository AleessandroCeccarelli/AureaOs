// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Elevation levels and shadow geometry policy.

/// Shadow elevation shared by windows, dialogs and transient surfaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowShadowStyle {
    /// Semantic shadow/elevation level.
    pub elevation: WindowElevation,
    /// Blur radius in logical pixels.
    pub blur_radius: f32,
    /// Vertical offset in logical pixels.
    pub offset_y: f32,
    /// Shadow opacity in the inclusive 0..=1 range.
    pub opacity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowElevation {
    Flat,
    Window,
    Floating,
    Dialog,
    Menu,
}

impl WindowShadowStyle {
    pub const fn for_elevation(elevation: WindowElevation) -> Self {
        match elevation {
            WindowElevation::Flat => Self {
                elevation,
                blur_radius: 0.0,
                offset_y: 0.0,
                opacity: 0.0,
            },
            WindowElevation::Window => Self {
                elevation,
                blur_radius: 24.0,
                offset_y: 8.0,
                opacity: 0.18,
            },
            WindowElevation::Floating => Self {
                elevation,
                blur_radius: 32.0,
                offset_y: 12.0,
                opacity: 0.22,
            },
            WindowElevation::Dialog => Self {
                elevation,
                blur_radius: 36.0,
                offset_y: 14.0,
                opacity: 0.26,
            },
            WindowElevation::Menu => Self {
                elevation,
                blur_radius: 20.0,
                offset_y: 6.0,
                opacity: 0.20,
            },
        }
    }

    pub fn is_valid(self) -> bool {
        self.blur_radius.is_finite()
            && self.blur_radius >= 0.0
            && self.offset_y.is_finite()
            && self.opacity.is_finite()
            && (0.0..=1.0).contains(&self.opacity)
    }
}
