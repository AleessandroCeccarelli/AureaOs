// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Desktop appearance mode and canonical desktop surface colors.

/// Appearance mode used by the compositor desktop surface.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DesktopTheme {
    /// Neutral light desktop surface token (#f3f3f3).
    #[default]
    Light,
    /// Neutral dark desktop surface token (#202020).
    Dark,
}

impl DesktopTheme {
    /// Returns the canonical desktop color as normalized RGBA channels.
    pub const fn desktop_color(self) -> [f32; 4] {
        match self {
            Self::Light => [0.9529, 0.9529, 0.9529, 1.0],
            Self::Dark => [0.1255, 0.1255, 0.1255, 1.0],
        }
    }
}

