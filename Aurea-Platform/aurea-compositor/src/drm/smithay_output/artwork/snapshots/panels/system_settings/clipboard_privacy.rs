// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Clipboard-history row of the Privacy settings page.
//!
//! The row rectangle is shared with pointer input through
//! `aurea_desktop_api::desktop_interaction::clipboard_history_layout`.

use aurea_desktop_api::desktop_interaction::clipboard_history_layout::settings_row_rect;
use aurea_human_interfaces::localization::ClipboardHistoryText;

use super::*;
use super::super::super::draw_panel_text as draw_ui_text;

/// Draws the row with its on/off switch.
pub(crate) fn draw_clipboard_history_row(
    pixels: &mut [u8],
    theme: DesktopTheme,
    locale: Locale,
    enabled: bool,
) -> Result<(), String> {
    const WIDTH: usize = 960;
    const HEIGHT: usize = 600;
    let row = settings_row_rect();
    let (left, top) = (row.x as usize, row.y as usize);
    let (right, bottom) = ((row.x + row.width) as usize, (row.y + row.height) as usize);
    let primary = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(theme, SemanticColorRole::SecondaryText);
    let border = semantic_rgba(theme, SemanticColorRole::SubtleBorder);
    let elevated = semantic_rgba(theme, SemanticColorRole::ElevatedSurface);
    let accent = semantic_rgba(theme, SemanticColorRole::PrimaryAccent);
    fill_rounded_panel_rect(pixels, left, top, right, bottom, 10, border);
    fill_rounded_panel_rect(
        pixels,
        left + 2,
        top + 2,
        right - 2,
        bottom - 2,
        9,
        elevated,
    );
    draw_ui_text(
        pixels,
        WIDTH,
        HEIGHT,
        ClipboardHistoryText::SettingTitle.resolve(locale),
        (left + 30) as i32,
        (top + 28) as i32,
        15.0,
        primary,
    )?;
    draw_ui_text(
        pixels,
        WIDTH,
        HEIGHT,
        ClipboardHistoryText::SettingDescription.resolve(locale),
        (left + 30) as i32,
        (top + 50) as i32,
        11.0,
        secondary,
    )?;
    // Switch: 44x20 track with a round thumb, as in the other Settings pages.
    let (x, y) = (right - 74, top + 26);
    let track = if enabled { accent } else { border };
    fill_rounded_panel_rect(pixels, x, y, x + 44, y + 20, 10, track);
    let thumb_x = if enabled { x + 26 } else { x + 4 };
    fill_rounded_panel_rect(
        pixels,
        thumb_x,
        y + 3,
        thumb_x + 14,
        y + 17,
        7,
        [255, 255, 255, 255],
    );
    Ok(())
}
