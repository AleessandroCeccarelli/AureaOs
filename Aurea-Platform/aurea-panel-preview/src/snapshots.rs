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

fn semantic_rgb(theme: DesktopTheme, role: SemanticColorRole) -> [u8; 3] {
    let color = resolve_color(role, color_scheme(theme))
        .expect("canonical AureaOS semantic color token must resolve");
    [color.red, color.green, color.blue]
}

fn semantic_rgba(theme: DesktopTheme, role: SemanticColorRole) -> [u8; 4] {
    let color = resolve_color(role, color_scheme(theme))
        .expect("canonical AureaOS semantic color token must resolve");
    [color.red, color.green, color.blue, color.alpha]
}

pub(crate) fn preview_semantic_rgb(theme: DesktopTheme, role: SemanticColorRole) -> [u8; 3] {
    semantic_rgb(theme, role)
}

#[path = "../../aurea-compositor/src/drm/smithay_output/artwork/snapshots/text_canvas.rs"]
mod text_canvas;

#[path = "../../aurea-compositor/src/drm/smithay_output/artwork/snapshots/notifications.rs"]
mod notifications;

pub(crate) use notifications::*;
