// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Raster snapshots for the Launcher clipboard-history flyout.
//!
//! Geometry comes from `desktop_interaction::clipboard_history_layout`, the
//! same module pointer input uses, so drawing and hit testing cannot drift.

use aurea_desktop_api::desktop::DockPresentationRect;
use aurea_desktop_api::desktop_interaction::clipboard_history_layout as layout;
use aurea_desktop_api::desktop_interaction::{
    ClipboardHistoryPanelSnapshot, ClipboardPanelHighlight,
};

use aurea_human_interfaces::localization::ClipboardHistoryText;

use super::text_canvas::{Canvas, truncate, wrap};
use super::*;

/// Raster density relative to logical pixels.
pub(crate) const FLYOUT_RASTER_SCALE: usize = super::text_canvas::RASTER_SCALE;

/// Header, entries and call-to-action of the flyout at 2x density. The panel
/// material and the Fluent icons are separate elements drawn beneath/above it.
pub(crate) fn clipboard_flyout_content_snapshot(
    theme: DesktopTheme,
    locale: Locale,
    size: (f32, f32),
    snapshot: &ClipboardHistoryPanelSnapshot,
) -> Result<ShmBufferSnapshot, String> {
    let width = (size.0 as usize) * FLYOUT_RASTER_SCALE;
    let height = (size.1 as usize) * FLYOUT_RASTER_SCALE;
    let mut canvas = Canvas {
        pixels: vec![0; width * height * 4],
        width,
        height,
    };
    let flyout = DockPresentationRect {
        x: 0.0,
        y: 0.0,
        width: size.0,
        height: size.1,
    };
    let field = semantic_rgba(theme, SemanticColorRole::ElevatedSurface);
    let border = semantic_rgba(theme, SemanticColorRole::SubtleBorder);
    let primary = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(theme, SemanticColorRole::SecondaryText);
    let accent = semantic_rgba(theme, SemanticColorRole::PrimaryAccent);
    let lit = [accent[0], accent[1], accent[2], 64];
    let tint = |active: bool| if active { lit } else { field };
    let text = ClipboardHistoryText::TurnedOff.resolve(locale);

    canvas.text(
        ClipboardHistoryText::Title.resolve(locale),
        16.0,
        30.0,
        15.0,
        primary,
    )?;
    if snapshot.enabled {
        canvas.fill_round(
            layout::clear_rect(flyout),
            6.0,
            tint(snapshot.highlight == Some(ClipboardPanelHighlight::Clear)),
        );
    }
    canvas.fill_round(
        DockPresentationRect {
            x: 12.0,
            y: 47.0,
            width: size.0 - 24.0,
            height: 1.0,
        },
        0.0,
        border,
    );

    if !snapshot.enabled {
        canvas.text(&truncate(text, 46), 16.0, 82.0, 12.0, secondary)?;
        canvas.text(
            &truncate(&text.chars().skip(46).collect::<String>(), 46),
            16.0,
            100.0,
            12.0,
            secondary,
        )?;
        let button = DockPresentationRect {
            x: 16.0,
            y: 120.0,
            width: size.0 - 32.0,
            height: 36.0,
        };
        canvas.fill_round(
            button,
            6.0,
            tint(snapshot.highlight == Some(ClipboardPanelHighlight::Enable)),
        );
        canvas.text(
            ClipboardHistoryText::TurnOn.resolve(locale),
            32.0,
            143.0,
            13.0,
            primary,
        )?;
    } else if snapshot.entries.is_empty() {
        for (line, text) in wrap(ClipboardHistoryText::Empty.resolve(locale), 40, 3)
            .iter()
            .enumerate()
        {
            canvas.text(text, 16.0, 76.0 + line as f32 * 17.0, 12.0, secondary)?;
        }
    } else {
        for (index, entry) in snapshot.entries.iter().enumerate() {
            let Some(row) = layout::row_rect(flyout, index) else {
                break;
            };
            canvas.fill_round(
                row,
                6.0,
                tint(snapshot.highlight == Some(ClipboardPanelHighlight::Row(index))),
            );
            canvas.text(
                &truncate(&entry.preview, 38),
                row.x + 12.0,
                row.y + 31.0,
                13.0,
                primary,
            )?;
        }
    }
    ShmBufferSnapshot::from_rgba8(width as u32, height as u32, canvas.pixels)
        .map_err(|error| format!("AureaOS clipboard flyout snapshot is invalid: {error}"))
}

/// Rounded tile behind a flyout icon button (toggle and clear).
pub(crate) fn clipboard_button_tile_snapshot(
    theme: DesktopTheme,
    active: bool,
) -> Result<ShmBufferSnapshot, String> {
    const SIZE: usize = 72;
    let mut canvas = Canvas {
        pixels: vec![0; SIZE * SIZE * 4],
        width: SIZE,
        height: SIZE,
    };
    let color = if active {
        semantic_rgba(theme, SemanticColorRole::ElevatedSurface)
    } else {
        semantic_rgba(theme, SemanticColorRole::SubtleBorder)
    };
    let side = (SIZE / FLYOUT_RASTER_SCALE) as f32;
    canvas.fill_round(
        DockPresentationRect {
            x: 0.0,
            y: 0.0,
            width: side,
            height: side,
        },
        8.0,
        color,
    );
    ShmBufferSnapshot::from_rgba8(SIZE as u32, SIZE as u32, canvas.pixels)
        .map_err(|error| format!("AureaOS clipboard tile snapshot is invalid: {error}"))
}
