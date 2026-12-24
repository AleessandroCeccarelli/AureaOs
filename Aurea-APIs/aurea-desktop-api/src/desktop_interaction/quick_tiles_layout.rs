// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Geometry of the Quick Settings panel: where it sits and where its toggle
//! tiles are. Drawing and pointer input both use these functions.
//!
//! Tile rectangles live in the panel's 256 x 160 reference space (the space
//! its artwork is drawn in); [`panel_point`] converts a screen point into it.

use crate::desktop::DockPresentationRect;

use super::QuickTile;

pub const REFERENCE_WIDTH: f32 = 256.0;
pub const REFERENCE_HEIGHT: f32 = 160.0;

/// Smallest raster density: even on a low-DPI screen the panel is drawn at
/// twice its reference size, so text never starts soft.
pub const MIN_RASTER_SCALE: usize = 2;
/// Largest raster density (2048 x 1280 pixels, about 10 MB): enough for a 4K
/// panel at 3x without letting an odd scale factor allocate without bound.
pub const MAX_RASTER_SCALE: usize = 8;

/// Integer supersampling factor for the panel's artwork.
///
/// The panel is laid out in a 256 x 160 reference space but shown at
/// `panel_physical_width` device pixels. Drawing the artwork at the whole
/// number of reference-space multiples that covers that width keeps text and
/// shapes sharp from Full HD to 4K; the GPU then only ever scales down.
pub fn raster_scale(panel_physical_width: f32) -> usize {
    if !panel_physical_width.is_finite() || panel_physical_width <= 0.0 {
        return MIN_RASTER_SCALE;
    }
    let needed = (panel_physical_width / REFERENCE_WIDTH).ceil() as usize;
    needed.clamp(MIN_RASTER_SCALE, MAX_RASTER_SCALE)
}

/// Final (not animated) panel rectangle in logical output pixels: compact,
/// anchored above the floating Dock, inside the output with 16 px gutters.
pub fn panel_rect(
    output_size: (f32, f32),
    dock_surface: Option<DockPresentationRect>,
) -> DockPresentationRect {
    let available_width = (output_size.0 - 32.0).max(1.0);
    let width = (output_size.0 * 0.34)
        .clamp(1.0, 420.0)
        .min(available_width);
    let height = width * (REFERENCE_HEIGHT / REFERENCE_WIDTH);
    let anchor_x = dock_surface
        .map(|surface| surface.x + surface.width / 2.0)
        .unwrap_or(output_size.0 / 2.0);
    let x = (anchor_x - width / 2.0).clamp(16.0, (output_size.0 - width - 16.0).max(16.0));
    let dock_top = dock_surface
        .map(|surface| surface.y)
        .unwrap_or(output_size.1 - 96.0);
    let y = (dock_top - height - 14.0).max(16.0);
    DockPresentationRect {
        x,
        y,
        width,
        height,
    }
}

/// Converts a logical output point into the panel's reference space; `None`
/// outside the panel.
pub fn panel_point(panel: DockPresentationRect, point: (f32, f32)) -> Option<(f32, f32)> {
    if !panel.contains(point) {
        return None;
    }
    Some((
        (point.0 - panel.x) * REFERENCE_WIDTH / panel.width,
        (point.1 - panel.y) * REFERENCE_HEIGHT / panel.height,
    ))
}

const TILE_TOP: f32 = 40.0;
const TILE_HEIGHT: f32 = 44.0;
const TILE_WIDTH: f32 = 108.0;
const TILE_GAP: f32 = 8.0;
const SIDE: f32 = 16.0;

/// Rectangle of `tile` in reference space.
pub const fn tile_rect(tile: QuickTile) -> DockPresentationRect {
    let column = match tile {
        QuickTile::DoNotDisturb => 0.0,
        QuickTile::AirplaneMode => 1.0,
    };
    DockPresentationRect {
        x: SIDE + column * (TILE_WIDTH + TILE_GAP),
        y: TILE_TOP,
        width: TILE_WIDTH,
        height: TILE_HEIGHT,
    }
}

/// Left inset of a tile's text, leaving room for its glyph.
pub const TILE_TEXT_INSET: f32 = 32.0;

/// Rectangle of the Fluent glyph inside `tile`, in reference space.
pub const fn tile_icon_rect(tile: QuickTile) -> DockPresentationRect {
    let rect = tile_rect(tile);
    DockPresentationRect {
        x: rect.x + 10.0,
        y: rect.y + (TILE_HEIGHT - 16.0) / 2.0,
        width: 16.0,
        height: 16.0,
    }
}

/// First y below the tiles, where further modules start.
pub const MODULES_TOP: f32 = TILE_TOP + TILE_HEIGHT + 8.0;

/// The tile under a reference-space point.
pub fn tile_at(point: (f32, f32)) -> Option<QuickTile> {
    QuickTile::ALL
        .into_iter()
        .find(|tile| tile_rect(*tile).contains(point))
}
