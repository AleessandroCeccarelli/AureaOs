// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Fluent glyphs of the Quick Settings tiles.
//!
//! The panel raster draws the tiles' plates and text; the glyphs are crisp GPU
//! textures placed over it so they follow the panel's open/close animation.
//! Positions come from the same `quick_tiles_layout` rectangles as input.

use aurea_desktop_api::desktop::DockPresentationRect;
use aurea_desktop_api::desktop_interaction::QuickTile;
use aurea_desktop_api::desktop_interaction::quick_tiles_layout::{
    REFERENCE_HEIGHT, REFERENCE_WIDTH, tile_icon_rect,
};
use aurea_human_interfaces::SymbolName;

use super::notifications::Pass;
use super::*;

fn symbol(tile: QuickTile) -> SymbolName {
    match tile {
        QuickTile::DoNotDisturb => SymbolName::DoNotDisturb,
        QuickTile::AirplaneMode => SymbolName::Airplane,
    }
}

impl SmithayDrmOutput {
    /// Draws the tile glyphs over a Quick Settings panel placed at
    /// `location` / `size` (physical pixels, already animated) with `opacity`.
    pub(in crate::drm::smithay_output) fn prepare_quick_tile_icons(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        location: (f64, f64),
        size: (i32, i32),
        opacity: f32,
        scale: f64,
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        let theme = scene.context_menu_theme();
        let tiles = scene.quick_tiles();
        let mut pass = Pass {
            renderer,
            theme,
            scale,
            elements,
        };
        let (width, height) = (f64::from(size.0) / scale, f64::from(size.1) / scale);
        for tile in QuickTile::ALL {
            let state = tiles.state(tile);
            let icon = tile_icon_rect(tile);
            let rect = DockPresentationRect {
                x: (location.0 / scale + width * f64::from(icon.x / REFERENCE_WIDTH)) as f32,
                y: (location.1 / scale + height * f64::from(icon.y / REFERENCE_HEIGHT)) as f32,
                width: (width * f64::from(icon.width / REFERENCE_WIDTH)) as f32,
                height: (height * f64::from(icon.height / REFERENCE_HEIGHT)) as f32,
            };
            // An active tile has the accent fill, so its glyph is white (the
            // Dark variant); otherwise it follows the desktop theme. An
            // unavailable tile is dimmed instead of drawn as a working one.
            let (glyph_theme, glyph_opacity) = if state.available && state.on {
                (DesktopTheme::Dark, opacity)
            } else if state.available {
                (theme, opacity)
            } else {
                (theme, opacity * 0.4)
            };
            self.push_symbol(
                &mut pass,
                symbol(tile),
                rect,
                1.0,
                glyph_theme,
                glyph_opacity,
            )?;
        }
        Ok(())
    }
}
