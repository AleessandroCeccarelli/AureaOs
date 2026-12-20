// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Appearance Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! Portal values to Aurea contract values.

use aurea_desktop_api::appearance::ColorScheme;

/// `color-scheme`: 0 no preference, 1 prefer dark, 2 prefer light. Without a
/// preference, and for any unknown value, applications stay light.
pub const fn scheme_from_portal(value: u32) -> ColorScheme {
    match value {
        1 => ColorScheme::Dark,
        _ => ColorScheme::Light,
    }
}

/// `contrast`: 0 no preference, 1 higher contrast.
pub const fn contrast_is_high(value: u32) -> bool {
    value == 1
}
