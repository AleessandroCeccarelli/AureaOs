// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_desktop_api::appearance::ColorScheme;

use super::{ElevationRole, resolve_shadow};

#[test]
fn resolves_every_canonical_elevation_shadow_in_both_color_schemes() {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        for role in [
            ElevationRole::Soft,
            ElevationRole::Dock,
            ElevationRole::Strong,
            ElevationRole::SnapBar,
            ElevationRole::Notification,
        ] {
            let shadow = resolve_shadow(role, scheme)
                .unwrap_or_else(|| panic!("missing {role:?} shadow for {scheme:?}"));
            assert!(shadow.offset_x.is_finite());
            assert!(shadow.offset_y.is_finite());
            assert!(shadow.blur_radius.is_finite());
            assert!(shadow.spread_radius.is_finite());
            assert!(shadow.blur_radius >= 0.0);
            assert!(shadow.color.alpha > 0);
        }
    }
}

#[test]
fn parses_rgba_shadow_without_losing_the_function_name() {
    let shadow =
        super::parse_shadow("0 8px 24px rgba(0, 0, 0, 0.10)").expect("rgba shadow should parse");

    assert_eq!(shadow.offset_x, 0.0);
    assert_eq!(shadow.offset_y, 8.0);
    assert_eq!(shadow.blur_radius, 24.0);
    assert_eq!(shadow.spread_radius, 0.0);
    assert_eq!(shadow.color.red, 0);
    assert_eq!(shadow.color.green, 0);
    assert_eq!(shadow.color.blue, 0);
    assert_eq!(shadow.color.alpha, 26);
}

#[test]
fn resolves_the_dedicated_dock_shadow() {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        assert!(
            resolve_shadow(ElevationRole::Dock, scheme).is_some(),
            "Dock elevation must resolve for {scheme:?}"
        );
    }
}
