// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_app::Palette;
use aurea_desktop_api::appearance::{AppearanceSnapshot, ColorScheme};

fn colours(palette: &Palette) -> [aurea_ui_paint::Color; 10] {
    [
        palette.background,
        palette.bar,
        palette.text,
        palette.subdued_text,
        palette.border,
        palette.accent,
        palette.on_accent,
        palette.critical,
        palette.hover,
        palette.card,
    ]
}

#[test]
fn every_colour_comes_from_a_theme_token_in_both_schemes() {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let palette = Palette::for_scheme(scheme);
        for colour in colours(&palette) {
            assert_ne!(colour, aurea_conspectus_app::MISSING_COLOR, "{scheme:?}");
        }
    }
}

#[test]
fn the_two_schemes_differ() {
    let light = Palette::for_scheme(ColorScheme::Light);
    let dark = Palette::for_scheme(ColorScheme::Dark);
    assert_ne!(light.background, dark.background);
    assert_ne!(light.text, dark.text);
}

#[test]
fn reduced_transparency_removes_the_scrim_and_the_shadow() {
    let mut appearance = AppearanceSnapshot {
        color_scheme: ColorScheme::Light,
        reduced_transparency: false,
        ..AppearanceSnapshot::default()
    };
    let normal = Palette::for_appearance(&appearance);
    assert!(normal.scrim.alpha > 0 && normal.shadow.alpha > 0);

    appearance.reduced_transparency = true;
    let reduced = Palette::for_appearance(&appearance);
    assert_eq!(reduced.scrim.alpha, 0);
    assert_eq!(reduced.shadow.alpha, 0);
    assert_eq!(reduced.text, normal.text);
}
