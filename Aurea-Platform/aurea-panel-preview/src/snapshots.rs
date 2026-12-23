// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stand-in for the compositor's `artwork::snapshots` namespace.
//!
//! The raster builders below are the compositor's own files, loaded by path.
//! They only need a handful of names from their parent module; this module
//! supplies exactly those, so the drawing code runs unmodified.

#![allow(dead_code, unused_imports)]

use aurea_desktop_api::appearance::{ColorScheme, SemanticColorRole};
use aurea_human_interfaces::{MaterialRole, resolve_color, resolve_material};

pub(crate) use crate::buffer::ShmBufferSnapshot;
pub(crate) use crate::text::draw_ui_text;
pub(crate) use crate::theme::DesktopTheme;
pub(crate) use aurea_desktop_api::desktop::DockPresentationRect;
pub(crate) use aurea_human_interfaces::localization::Locale;

fn color_scheme(theme: DesktopTheme) -> ColorScheme {
    match theme {
        DesktopTheme::Light => ColorScheme::Light,
        DesktopTheme::Dark => ColorScheme::Dark,
    }
}

pub(crate) fn semantic_rgb(theme: DesktopTheme, role: SemanticColorRole) -> [u8; 3] {
    let color = resolve_color(role, color_scheme(theme))
        .expect("canonical AureaOS semantic color token must resolve");
    [color.red, color.green, color.blue]
}

pub(crate) fn semantic_rgba(theme: DesktopTheme, role: SemanticColorRole) -> [u8; 4] {
    let color = resolve_color(role, color_scheme(theme))
        .expect("canonical AureaOS semantic color token must resolve");
    [color.red, color.green, color.blue, color.alpha]
}

pub(crate) fn preview_semantic_rgb(theme: DesktopTheme, role: SemanticColorRole) -> [u8; 3] {
    semantic_rgb(theme, role)
}

/// Floating Acrylic fill and border (the Quick Settings panel material);
/// same recipe as the compositor's `floating_panel_material`.
pub(crate) fn floating_panel_material(
    theme: DesktopTheme,
    reduced_transparency: bool,
) -> ([u8; 4], [u8; 4]) {
    let material = resolve_material(MaterialRole::FloatingAcrylic, color_scheme(theme))
        .expect("canonical floating Acrylic material must resolve");
    let fill = if reduced_transparency {
        material.opaque_fallback.or(material.fill)
    } else {
        material.fill
    }
    .expect("canonical floating Acrylic fill must resolve");
    let mut border = material.border.unwrap_or(fill);
    if reduced_transparency {
        border.alpha = 255;
    }
    (
        [fill.red, fill.green, fill.blue, fill.alpha],
        [border.red, border.green, border.blue, border.alpha],
    )
}

#[path = "../../aurea-compositor/src/drm/smithay_output/artwork/snapshots/panel_pixels.rs"]
mod panel_pixels;
pub(crate) use panel_pixels::{fill_panel_rect, fill_rounded_panel_rect};

#[path = "../../aurea-compositor/src/drm/smithay_output/artwork/snapshots/text_canvas.rs"]
mod text_canvas;

#[path = "../../aurea-compositor/src/drm/smithay_output/artwork/snapshots/notifications.rs"]
mod notifications;

#[path = "../../aurea-compositor/src/drm/smithay_output/artwork/snapshots/notification_center.rs"]
mod notification_center;

pub(crate) use notification_center::*;
pub(crate) use notifications::*;
