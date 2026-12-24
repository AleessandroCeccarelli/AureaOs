// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Raster density of the modal and floating panels.
//!
//! Panels are drawn in a fixed reference space and shown at a size that
//! depends on the output. Rasterizing at an integer multiple that covers the
//! panel's physical width keeps text and shapes sharp from Full HD to 5K,
//! instead of stretching a low-resolution texture.

use aurea_desktop_api::desktop_interaction::quick_tiles_layout::MAX_RASTER_SCALE;
use aurea_desktop_api::desktop_interaction::DesktopPanelKind;

/// Width of the compact panels' reference space.
const COMPACT_REFERENCE_WIDTH: f32 = 256.0;
/// Width of the System Settings reference space.
const SETTINGS_REFERENCE_WIDTH: f32 = 960.0;

/// Physical width of a centered modal panel, as the presenter sizes it.
pub(super) fn modal_panel_physical_width(panel: DesktopPanelKind, output_width: i32) -> i32 {
    let (ratio, max_width) = match panel {
        DesktopPanelKind::SystemSettings => (88_i32, 1280_i32),
        DesktopPanelKind::EmojiPicker => (58, 720),
        _ => (75, 960),
    };
    output_width
        .saturating_mul(ratio)
        .saturating_div(100)
        .min(max_width)
        .max(1)
}

/// Integer raster scale so that `reference_width` units cover
/// `physical_width` device pixels; at least 2, at most the panel maximum.
pub(super) fn raster_scale_for(panel: DesktopPanelKind, physical_width: f32) -> usize {
    let reference = if panel == DesktopPanelKind::SystemSettings {
        SETTINGS_REFERENCE_WIDTH
    } else {
        COMPACT_REFERENCE_WIDTH
    };
    if !physical_width.is_finite() || physical_width <= 0.0 {
        return 2;
    }
    ((physical_width / reference).ceil() as usize).clamp(2, MAX_RASTER_SCALE)
}
