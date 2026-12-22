// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Toggle tiles at the top of the Dock Quick Settings panel: Do not disturb
//! first, Airplane mode beside it. Rectangles come from
//! `aurea_desktop_api::desktop_interaction::quick_tiles_layout`, the same ones
//! pointer input uses.

use aurea_desktop_api::desktop_interaction::quick_tiles_layout::{
    MODULES_TOP, TILE_TEXT_INSET, tile_rect,
};
use aurea_desktop_api::desktop_interaction::{QuickTile, QuickTilesSnapshot};
use aurea_human_interfaces::localization::QuickTilesText as Text;

use super::*;

const WIDTH: usize = 256;
const HEIGHT: usize = 160;

/// First row (reference pixels) below the tiles.
pub(super) fn modules_top() -> usize {
    MODULES_TOP.ceil() as usize
}

fn title(tile: QuickTile) -> Text {
    match tile {
        QuickTile::DoNotDisturb => Text::DoNotDisturb,
        QuickTile::AirplaneMode => Text::AirplaneMode,
    }
}

pub(super) fn draw_quick_tiles(
    pixels: &mut [u8],
    theme: DesktopTheme,
    locale: Locale,
    tiles: QuickTilesSnapshot,
) -> Result<(), String> {
    let primary = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(theme, SemanticColorRole::SecondaryText);
    let elevated = semantic_rgba(theme, SemanticColorRole::ElevatedSurface);
    let border = semantic_rgba(theme, SemanticColorRole::SubtleBorder);
    let accent = semantic_rgba(theme, SemanticColorRole::PrimaryAccent);
    for tile in QuickTile::ALL {
        let state = tiles.state(tile);
        let rect = tile_rect(tile);
        let (left, top) = (rect.x as usize, rect.y as usize);
        let (right, bottom) = (
            (rect.x + rect.width) as usize,
            (rect.y + rect.height) as usize,
        );
        let (fill, title_color, detail_color) = if !state.available {
            (elevated, secondary, secondary)
        } else if state.on {
            // Active tiles use the accent with white text, as in Windows 11.
            (accent, [255, 255, 255], [255, 255, 255])
        } else {
            (elevated, primary, secondary)
        };
        fill_rounded_panel_rect(pixels, left, top, right, bottom, 8, border);
        fill_rounded_panel_rect(pixels, left + 1, top + 1, right - 1, bottom - 1, 7, fill);
        draw_ui_text(
            pixels,
            WIDTH,
            HEIGHT,
            title(tile).resolve(locale),
            left as i32 + TILE_TEXT_INSET as i32,
            (top + 20) as i32,
            9.0,
            title_color,
        )?;
        let detail = if !state.available {
            Text::Unavailable
        } else if state.on {
            Text::On
        } else {
            Text::Off
        };
        draw_ui_text(
            pixels,
            WIDTH,
            HEIGHT,
            detail.resolve(locale),
            left as i32 + TILE_TEXT_INSET as i32,
            (top + 34) as i32,
            7.5,
            detail_color,
        )?;
    }
    Ok(())
}
