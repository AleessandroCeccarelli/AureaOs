// SPDX-License-Identifier: GPL-3.0-or-later

use aurea_desktop_api::appearance::{
    ColorScheme, FormProfile, PaletteId, ThemePreference,
    typography::FontFamilyPreference,
    wire::{
        color_scheme_from_wire_id, color_scheme_wire_id, font_family_preference_from_wire,
        font_family_preference_kind_wire_id, form_profile_from_wire_id, form_profile_wire_id,
        palette_from_wire_id, palette_wire_id, theme_preference_from_wire_id,
        theme_preference_wire_id,
    },
};

#[test]
fn appearance_enum_wire_ids_round_trip() {
    for value in [
        ThemePreference::System,
        ThemePreference::Light,
        ThemePreference::Dark,
    ] {
        assert_eq!(
            theme_preference_from_wire_id(theme_preference_wire_id(value)),
            Some(value)
        );
    }
    for value in [ColorScheme::Light, ColorScheme::Dark] {
        assert_eq!(
            color_scheme_from_wire_id(color_scheme_wire_id(value)),
            Some(value)
        );
    }
    assert_eq!(
        palette_from_wire_id(palette_wire_id(PaletteId::Aurea)),
        Some(PaletteId::Aurea)
    );
    assert_eq!(
        form_profile_from_wire_id(form_profile_wire_id(FormProfile::Aurea)),
        Some(FormProfile::Aurea)
    );
}

#[test]
fn typography_preference_wire_mapping_rejects_malformed_pairs() {
    let system = FontFamilyPreference::SystemDefault;
    assert_eq!(
        font_family_preference_kind_wire_id(&system),
        "system_default"
    );
    assert_eq!(
        font_family_preference_from_wire("system_default", ""),
        Some(system)
    );

    let family = FontFamilyPreference::Family("Aurea Sans".to_owned());
    assert_eq!(font_family_preference_kind_wire_id(&family), "family");
    assert_eq!(
        font_family_preference_from_wire("family", "Aurea Sans"),
        Some(family)
    );

    assert_eq!(
        font_family_preference_from_wire("system_default", "Aurea Sans"),
        None
    );
    assert_eq!(font_family_preference_from_wire("family", "  "), None);
    assert_eq!(
        font_family_preference_from_wire("unknown", "Aurea Sans"),
        None
    );
}

#[test]
fn unknown_appearance_wire_ids_are_rejected() {
    assert_eq!(theme_preference_from_wire_id("auto"), None);
    assert_eq!(color_scheme_from_wire_id("automatic"), None);
    assert_eq!(palette_from_wire_id("other"), None);
    assert_eq!(form_profile_from_wire_id("other"), None);
}
