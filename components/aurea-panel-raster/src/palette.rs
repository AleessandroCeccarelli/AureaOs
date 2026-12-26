// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Raster
// Copyright (C) 2026 Alessandro Ceccarelli

//! Design-token lookups shared by the builders.

use aurea_desktop_api::appearance::{ColorScheme, SemanticColorRole};
use aurea_human_interfaces::{
    MaterialRole, RadiusRole, resolve_color, resolve_material, resolve_radius,
};

pub fn semantic_rgb(scheme: ColorScheme, role: SemanticColorRole) -> [u8; 3] {
    let color =
        resolve_color(role, scheme).expect("canonical AureaOS semantic color token must resolve");
    [color.red, color.green, color.blue]
}

pub fn semantic_rgba(scheme: ColorScheme, role: SemanticColorRole) -> [u8; 4] {
    let color =
        resolve_color(role, scheme).expect("canonical AureaOS semantic color token must resolve");
    [color.red, color.green, color.blue, color.alpha]
}

/// Notification material fill and border; opaque when transparency is reduced.
pub fn resolve_notification_material(
    scheme: ColorScheme,
    reduced_transparency: bool,
) -> ([u8; 4], [u8; 4]) {
    let material = resolve_material(MaterialRole::Notification, scheme)
        .expect("canonical notification material must resolve");
    let fill = if reduced_transparency {
        material.opaque_fallback.or(material.fill)
    } else {
        material.fill
    }
    .expect("canonical notification fill must resolve");
    let mut border = material.border.unwrap_or(fill);
    if reduced_transparency {
        border.alpha = 255;
    }
    (
        [fill.red, fill.green, fill.blue, fill.alpha],
        [border.red, border.green, border.blue, border.alpha],
    )
}

/// Canonical corner radius in logical pixels, from the shared design tokens.
pub fn radius(role: RadiusRole) -> f32 {
    resolve_radius(role).expect("canonical corner radius token must resolve")
}
