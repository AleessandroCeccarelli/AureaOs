// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable wire identifiers for shared appearance and typography contracts.
//!
//! These values are protocol identifiers, not localized labels or Rust Debug
//! output. D-Bus adapters must use this exhaustive mapping.

use super::{
    ColorScheme, FormProfile, PaletteId, ThemePreference,
    typography::FontFamilyPreference,
};

pub const fn theme_preference_wire_id(value: ThemePreference) -> &'static str {
    match value {
        ThemePreference::System => "system",
        ThemePreference::Light => "light",
        ThemePreference::Dark => "dark",
    }
}

pub fn theme_preference_from_wire_id(value: &str) -> Option<ThemePreference> {
    Some(match value {
        "system" => ThemePreference::System,
        "light" => ThemePreference::Light,
        "dark" => ThemePreference::Dark,
        _ => return None,
    })
}

pub const fn color_scheme_wire_id(value: ColorScheme) -> &'static str {
    match value {
        ColorScheme::Light => "light",
        ColorScheme::Dark => "dark",
    }
}

pub fn color_scheme_from_wire_id(value: &str) -> Option<ColorScheme> {
    Some(match value {
        "light" => ColorScheme::Light,
        "dark" => ColorScheme::Dark,
        _ => return None,
    })
}

pub const fn palette_wire_id(value: PaletteId) -> &'static str {
    match value {
        PaletteId::Aurea => "aurea",
    }
}

pub fn palette_from_wire_id(value: &str) -> Option<PaletteId> {
    Some(match value {
        "aurea" => PaletteId::Aurea,
        _ => return None,
    })
}

pub const fn form_profile_wire_id(value: FormProfile) -> &'static str {
    match value {
        FormProfile::Aurea => "aurea",
    }
}

pub fn form_profile_from_wire_id(value: &str) -> Option<FormProfile> {
    Some(match value {
        "aurea" => FormProfile::Aurea,
        _ => return None,
    })
}

pub const fn font_family_preference_kind_wire_id(
    value: &FontFamilyPreference,
) -> &'static str {
    match value {
        FontFamilyPreference::SystemDefault => "system_default",
        FontFamilyPreference::Family(_) => "family",
    }
}

/// Decodes a preference kind and family field without accepting aliases.
///
/// system_default requires an empty family field. family requires a non-empty
/// family name; canonical catalog resolution belongs to the settings authority.
pub fn font_family_preference_from_wire(
    kind: &str,
    family_name: &str,
) -> Option<FontFamilyPreference> {
    match kind {
        "system_default" if family_name.is_empty() => {
            Some(FontFamilyPreference::SystemDefault)
        }
        "family" if !family_name.trim().is_empty() => {
            Some(FontFamilyPreference::Family(family_name.to_owned()))
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/appearance/wire_tests.rs"]
mod tests;
