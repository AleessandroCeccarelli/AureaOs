// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

//! Appearance mode of a preview scene.

use aurea_desktop_api::appearance::ColorScheme;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DesktopTheme {
    #[default]
    Light,
    Dark,
}

impl DesktopTheme {
    pub fn scheme(self) -> ColorScheme {
        match self {
            Self::Light => ColorScheme::Light,
            Self::Dark => ColorScheme::Dark,
        }
    }
}
