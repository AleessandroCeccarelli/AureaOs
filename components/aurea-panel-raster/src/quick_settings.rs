// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Raster
// Copyright (C) 2026 Alessandro Ceccarelli

//! The Quick Settings panel: title, toggle tiles, brightness and volume
//! sliders. The panel material and the Fluent glyphs (tile icons and slider
//! icons) are separate elements.
//!
//! Drawn in the panel's 256 x 160 reference space (`quick_tiles_layout`), at
//! an integer `raster_scale` chosen for the device, so the same code is sharp
//! on any screen. Rectangles come from `quick_tiles_layout` and
//! `quick_sliders_layout`, the same ones pointer input uses.

use aurea_desktop_api::appearance::SemanticColorRole;
use aurea_desktop_api::desktop::DockPresentationRect;
use aurea_desktop_api::desktop_interaction::quick_sliders_layout::{
    KNOB_RADIUS, knob_x, track_span,
};
use aurea_desktop_api::desktop_interaction::quick_tiles_layout::{
    REFERENCE_HEIGHT, REFERENCE_WIDTH, TILE_TEXT_INSET, tile_rect,
};
use aurea_desktop_api::desktop_interaction::{
    QuickSlider, QuickSlidersSnapshot, QuickTile, QuickTilesSnapshot,
};
use aurea_human_interfaces::RadiusRole;
use aurea_human_interfaces::localization::QuickTilesText as Text;

use crate::{
    Canvas, PanelStyle, RasterSurface,
    palette::{radius, semantic_rgb, semantic_rgba},
};

const TRACK_HEIGHT: f32 = 4.0;

fn tile_title(tile: QuickTile) -> Text {
    match tile {
        QuickTile::DoNotDisturb => Text::DoNotDisturb,
        QuickTile::AirplaneMode => Text::AirplaneMode,
    }
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> DockPresentationRect {
    DockPresentationRect {
        x,
        y,
        width,
        height,
    }
}

pub fn quick_settings_surface(
    style: &PanelStyle,
    tiles: QuickTilesSnapshot,
    sliders: QuickSlidersSnapshot,
) -> Result<RasterSurface, String> {
    let mut canvas = style.canvas(REFERENCE_WIDTH, REFERENCE_HEIGHT)?;
    canvas.text(
        Text::PanelTitle.resolve(style.locale),
        24.0,
        34.0,
        12.0,
        semantic_rgb(style.scheme, SemanticColorRole::PrimaryText),
    )?;
    draw_tiles(&mut canvas, style, tiles)?;
    draw_sliders(&mut canvas, style, sliders);
    canvas.finish()
}

fn draw_tiles(
    canvas: &mut Canvas,
    style: &PanelStyle,
    tiles: QuickTilesSnapshot,
) -> Result<(), String> {
    let scheme = style.scheme;
    let primary = semantic_rgb(scheme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(scheme, SemanticColorRole::SecondaryText);
    let elevated = semantic_rgba(scheme, SemanticColorRole::ElevatedSurface);
    let border = semantic_rgba(scheme, SemanticColorRole::SubtleBorder);
    let accent = semantic_rgba(scheme, SemanticColorRole::PrimaryAccent);
    for tile in QuickTile::ALL {
        let state = tiles.state(tile);
        let area = tile_rect(tile);
        let (fill, title_color, detail_color) = if !state.available {
            (elevated, secondary, secondary)
        } else if state.on {
            // Active tiles use the accent with the theme's text-on-accent color:
            // white on the light accent, dark on the light-blue dark accent.
            let on_accent = semantic_rgb(scheme, SemanticColorRole::TextOnAccent);
            (accent, on_accent, on_accent)
        } else {
            (elevated, primary, secondary)
        };
        let tile_radius = radius(RadiusRole::Control);
        canvas.fill_round(area, tile_radius, border);
        canvas.fill_round(
            rect(
                area.x + 1.0,
                area.y + 1.0,
                area.width - 2.0,
                area.height - 2.0,
            ),
            tile_radius - 1.0,
            fill,
        );
        canvas.text(
            tile_title(tile).resolve(style.locale),
            area.x + TILE_TEXT_INSET,
            area.y + 20.0,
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
        canvas.text(
            detail.resolve(style.locale),
            area.x + TILE_TEXT_INSET,
            area.y + 34.0,
            7.5,
            detail_color,
        )?;
    }
    Ok(())
}

fn draw_sliders(canvas: &mut Canvas, style: &PanelStyle, sliders: QuickSlidersSnapshot) {
    let scheme = style.scheme;
    let rail = semantic_rgba(scheme, SemanticColorRole::SubtleBorder);
    let accent = semantic_rgba(scheme, SemanticColorRole::PrimaryAccent);
    let muted = semantic_rgba(scheme, SemanticColorRole::SecondaryText);
    for slider in QuickSlider::ALL {
        let (Some(state), Some((start, end, y)), Some(knob)) = (
            sliders.state(slider),
            track_span(&sliders, slider),
            sliders
                .state(slider)
                .and_then(|state| knob_x(&sliders, slider, state.percent)),
        ) else {
            continue;
        };
        let (left, right) = (start - KNOB_RADIUS, end + KNOB_RADIUS);
        let top = y - TRACK_HEIGHT / 2.0;
        canvas.fill_round(rect(left, top, right - left, TRACK_HEIGHT), 2.0, rail);
        let fill = if state.muted { muted } else { accent };
        canvas.fill_round(rect(left, top, knob - left, TRACK_HEIGHT), 2.0, fill);
        // The knob: a white disc with an accent ring so it reads on both themes.
        let r = KNOB_RADIUS;
        canvas.fill_round(rect(knob - r, y - r, 2.0 * r, 2.0 * r), r, fill);
        canvas.fill_round(
            rect(
                knob - r + 2.0,
                y - r + 2.0,
                2.0 * (r - 2.0),
                2.0 * (r - 2.0),
            ),
            r - 2.0,
            [255, 255, 255, 255],
        );
    }
}
