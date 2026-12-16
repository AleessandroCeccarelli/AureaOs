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


#[test]
fn row_style_resolves_hover_pressed_focus_and_disabled_states() {
    use aurea_human_interfaces::MenuItemVisualState;

    let theme = ApplicationMenuTheme::resolve(ColorScheme::Light, false, false, false)
        .expect("menu theme");
    let normal = theme.row_style(MenuItemVisualState {
        enabled: true,
        ..MenuItemVisualState::default()
    });
    let hovered = theme.row_style(MenuItemVisualState {
        enabled: true,
        hovered: true,
        focused: true,
        ..MenuItemVisualState::default()
    });
    let pressed = theme.row_style(MenuItemVisualState {
        enabled: true,
        pressed: true,
        focused: true,
        ..MenuItemVisualState::default()
    });
    let disabled = theme.row_style(MenuItemVisualState {
        enabled: false,
        hovered: true,
        focused: true,
        checked: true,
        ..MenuItemVisualState::default()
    });

    assert!(normal.foreground.is_some());
    assert_eq!(normal.background, None);
    assert_eq!(hovered.background, theme.hover_fill);
    assert_eq!(hovered.focus_border, theme.focus_border);
    assert_eq!(pressed.background, theme.pressed_fill);
    assert_eq!(disabled.background, None);
    assert_eq!(disabled.focus_border, None);
    assert!(disabled.foreground.unwrap().alpha <= normal.foreground.unwrap().alpha);
    assert!(disabled.shortcut.unwrap().alpha <= theme.secondary_text.unwrap().alpha);
}
