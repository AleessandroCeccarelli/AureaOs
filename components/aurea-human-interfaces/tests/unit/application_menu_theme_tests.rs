// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_desktop_api::appearance::ColorScheme;
use aurea_human_interfaces::ApplicationMenuTheme;

#[test]
fn light_and_dark_schemes_resolve_menu_surface_and_text() {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let theme = ApplicationMenuTheme::resolve(scheme, false, false, false)
            .expect("canonical menu theme");
        assert!(theme.surface.fill.is_some());
        assert!(theme.surface.border.is_some());
        assert!(theme.primary_text.is_some());
        assert!(theme.secondary_text.is_some());
        assert!(theme.hover_motion.is_some());
        assert!(theme.entrance_motion.is_some());
        assert!(theme.exit_motion.is_some());
        assert!(theme.surface.backdrop_blur_px.is_some());
    }
}

#[test]
fn reduced_transparency_uses_opaque_surface_without_backdrop_effects() {
    let theme = ApplicationMenuTheme::resolve(ColorScheme::Light, false, true, false)
        .expect("reduced-transparency theme");
    assert!(theme.surface.fill.is_some());
    assert_eq!(theme.surface.backdrop_blur_px, None);
    assert_eq!(theme.surface.saturation_percent, None);
}

#[test]
fn high_contrast_uses_stronger_edges_and_keeps_disabled_text_legible() {
    let theme = ApplicationMenuTheme::resolve(ColorScheme::Dark, false, false, true)
        .expect("high-contrast theme");
    assert_eq!(theme.disabled_opacity, 1.0);
    assert!(theme.surface.border.is_some());
    assert!(theme.focus_border.is_some());
    assert_eq!(theme.surface.backdrop_blur_px, None);
}

#[test]
fn reduced_motion_makes_all_menu_transitions_immediate() {
    let theme = ApplicationMenuTheme::resolve(ColorScheme::Light, true, false, false)
        .expect("reduced-motion theme");
    assert_eq!(theme.hover_motion.unwrap().duration_ms, 0);
    assert_eq!(theme.entrance_motion.unwrap().duration_ms, 0);
    assert_eq!(theme.exit_motion.unwrap().duration_ms, 0);
}
