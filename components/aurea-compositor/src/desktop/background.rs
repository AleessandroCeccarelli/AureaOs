// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Selects and resolves the desktop background source.

use super::DesktopTheme;

/// Background source currently supported by the desktop surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DesktopBackground {
    /// Use the color associated with the active desktop theme.
    ThemeDefault,
    /// Use an explicit normalized RGBA color.
    SolidColor([f32; 4]),
}

impl Default for DesktopBackground {
    fn default() -> Self {
        Self::ThemeDefault
    }
}

impl DesktopBackground {
    /// Creates a solid background only when all channels are finite and normalized.
    pub fn solid_color(color: [f32; 4]) -> Option<Self> {
        color
            .iter()
            .all(|channel| channel.is_finite() && (0.0..=1.0).contains(channel))
            .then_some(Self::SolidColor(color))
    }

    /// Resolves the selected source to an opaque desktop color.
    pub fn resolve(self, theme: DesktopTheme) -> [f32; 4] {
        match self {
            Self::ThemeDefault => theme.desktop_color(),
            Self::SolidColor(mut color) => {
                color[3] = 1.0;
                color
            }
        }
    }
}

