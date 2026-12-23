// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stand-in for the compositor's `snapshots::panels` namespace, giving the
//! Quick Settings tile and slider builders (loaded unchanged by path) the
//! names they expect from their parent.

#![allow(dead_code, unused_imports)]

use aurea_desktop_api::appearance::SemanticColorRole;
use aurea_desktop_api::desktop_interaction::{QuickSlidersSnapshot, QuickTilesSnapshot};

use crate::snapshots::*;

#[path = "../../aurea-compositor/src/drm/smithay_output/artwork/snapshots/panels/quick_tiles.rs"]
mod quick_tiles;

#[path = "../../aurea-compositor/src/drm/smithay_output/artwork/snapshots/panels/quick_sliders.rs"]
mod quick_sliders;

/// Draws the Quick Settings tiles and sliders into a 256 x 160 premultiplied raster.
pub(crate) fn draw_quick_settings(
    pixels: &mut [u8],
    theme: DesktopTheme,
    locale: Locale,
    tiles: QuickTilesSnapshot,
    sliders: QuickSlidersSnapshot,
) -> Result<(), String> {
    quick_tiles::draw_quick_tiles(pixels, theme, locale, tiles)?;
    quick_sliders::draw_quick_sliders(pixels, theme, sliders)
}
