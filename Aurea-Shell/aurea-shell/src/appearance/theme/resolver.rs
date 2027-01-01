// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Pure resolution of user theme preferences into effective color schemes.

use aurea_desktop_api::appearance::{AppearanceSnapshot, ColorScheme, ThemePreference};

pub(crate) fn apply_preference(
    mut snapshot: AppearanceSnapshot,
    preference: ThemePreference,
) -> AppearanceSnapshot {
    snapshot.preference = preference;
    snapshot.color_scheme = match preference {
        ThemePreference::System => snapshot.color_scheme,
        ThemePreference::Light => ColorScheme::Light,
        ThemePreference::Dark => ColorScheme::Dark,
    };
    snapshot
}
