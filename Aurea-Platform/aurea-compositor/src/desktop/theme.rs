// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Desktop appearance mode and canonical desktop surface colors.

use aurea_desktop_api::appearance::{ColorScheme, SemanticColorRole};
use aurea_human_interfaces::{RgbaColor, resolve_color};

/// Appearance mode used by the compositor desktop surface.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DesktopTheme {
    /// Neutral light desktop surface resolved from Human Interfaces tokens.
    #[default]
    Light,
    /// Neutral dark desktop surface resolved from Human Interfaces tokens.
    Dark,
}

impl DesktopTheme {
    /// Returns the canonical desktop color as normalized RGBA channels.
    ///
    /// The compositor deliberately does not own a second copy of the desktop
    /// palette. Human Interfaces remains the single source of truth.
    pub fn desktop_color(self) -> [f32; 4] {
        let scheme = match self {
            Self::Light => ColorScheme::Light,
            Self::Dark => ColorScheme::Dark,
        };
        let color = resolve_color(SemanticColorRole::DesktopSurface, scheme)
            .expect("canonical desktop surface token must resolve");
        normalize(color)
    }
}

fn normalize(color: RgbaColor) -> [f32; 4] {
    [
        f32::from(color.red) / 255.0,
        f32::from(color.green) / 255.0,
        f32::from(color.blue) / 255.0,
        f32::from(color.alpha) / 255.0,
    ]
}
