// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Draws the menu row and the tab row from layouts and theme tokens.

use super::canvas::Canvas;
use super::flatten;
use super::icon_paint::draw_icon;
use super::icon_raster::IconCache;
use super::icon_source::ChromeIcon;
use super::menu_layout::{NEW_TAB_RADIUS, group_label};
use super::tab_layout::CLOSE_AREA_PX;
use super::{CHROME_HEIGHT, CHROME_ROW_PX, MenuLayout, TabLayout};
use crate::TerminalPalette;
use crate::font_backend::UiFont;

const TAB_RADIUS: u32 = 9;
const UNDERLINE_PX: u32 = 3;
const TAB_ICON_PX: u32 = 20;
const CLOSE_ICON_PX: u32 = 14;
const NEW_TAB_ICON_PX: u32 = 16;
const TAB_TEXT_INSET: f32 = 12.0;

fn rgb(color: crate::Color) -> (u8, u8, u8) {
    (color.red, color.green, color.blue)
}

/// Paint the whole chrome into `bytes` (ARGB8888, `(device width, scale)` x `CHROME_HEIGHT * scale`).
/// Layouts, `font` and all geometry are in logical pixels.
/// `font` is optional: without a UI font only shapes and icons are drawn.
pub fn paint_chrome<I>(
    bytes: &mut [u8],
    (width, scale): (u32, u32),
    palette: TerminalPalette,
    menu: &MenuLayout,
    tabs: &TabLayout<I>,
    mut font: Option<&mut UiFont>,
    icons: &mut IconCache,
) {
    let mut canvas = Canvas::new(bytes, width, scale);
    let separator = flatten(palette.control_hover, palette.toolbar);
    let logical_width = width.div_ceil(scale.max(1));
    canvas.fill(0, 0, logical_width, CHROME_ROW_PX, palette.toolbar);
    canvas.fill(
        0,
        CHROME_ROW_PX,
        logical_width,
        CHROME_ROW_PX,
        palette.tab_strip,
    );
    canvas.fill(0, CHROME_ROW_PX - 1, logical_width, 1, separator);

    let baseline = |row: u32, font: &UiFont| {
        (row * CHROME_ROW_PX) as i32
            + ((CHROME_ROW_PX as f32 - font.line_height()) / 2.0 + font.ascent()).round() as i32
    };

    // Menu row: labels, divider, round new tab button.
    if let Some(font) = font.as_deref_mut() {
        let y = baseline(0, font);
        for &(group, left, right) in &menu.items {
            let label = group_label(group);
            let x = left + (right - left - font.measure(label)) / 2.0;
            font.draw(
                canvas.bytes,
                width,
                (x, y),
                label,
                rgb(palette.text_primary),
            );
        }
    }
    let middle = CHROME_ROW_PX as f32 / 2.0;
    canvas.fill(
        menu.separator_x as u32,
        12,
        1,
        CHROME_ROW_PX - 24,
        separator,
    );
    canvas.circle(
        (menu.new_tab_center_x, middle),
        NEW_TAB_RADIUS,
        0.0,
        flatten(palette.control_hover, palette.toolbar),
    );
    canvas.circle(
        (menu.new_tab_center_x, middle),
        NEW_TAB_RADIUS,
        1.0,
        flatten(palette.border, palette.toolbar),
    );
    draw_icon(
        &mut canvas,
        icons,
        ChromeIcon::NewTab,
        NEW_TAB_ICON_PX,
        (
            (menu.new_tab_center_x - NEW_TAB_ICON_PX as f32 / 2.0) as u32,
            (CHROME_ROW_PX - NEW_TAB_ICON_PX) / 2,
        ),
        palette.text_primary,
    );

    // Tab row.
    let row_top = CHROME_ROW_PX;
    for slot in &tabs.slots {
        let (left, right) = (slot.left as u32, slot.right as u32);
        let width_px = right - left;
        let (title_color, close_color) = if slot.active {
            canvas.fill_top_rounded(
                (left, row_top + 4, width_px, CHROME_ROW_PX - 4),
                TAB_RADIUS,
                palette.tab_active,
            );
            canvas.fill(
                left,
                CHROME_HEIGHT - UNDERLINE_PX,
                width_px,
                UNDERLINE_PX,
                palette.accent,
            );
            (palette.text_primary, palette.text_secondary)
        } else {
            (palette.text_secondary, palette.text_secondary)
        };
        draw_icon(
            &mut canvas,
            icons,
            ChromeIcon::Terminal,
            TAB_ICON_PX,
            (
                left + 12,
                row_top + 4 + (CHROME_ROW_PX - 4 - TAB_ICON_PX - UNDERLINE_PX) / 2 + 1,
            ),
            palette.text_primary,
        );
        if let Some(font) = font.as_deref_mut() {
            let text_left = slot.left + 12.0 + TAB_ICON_PX as f32 + TAB_TEXT_INSET - 4.0;
            let room = slot.right - CLOSE_AREA_PX - text_left;
            let title = font.fit(&slot.title, room);
            let y = baseline(1, font) + 1;
            font.draw(
                canvas.bytes,
                width,
                (text_left, y),
                &title,
                rgb(title_color),
            );
        }
        draw_icon(
            &mut canvas,
            icons,
            ChromeIcon::CloseTab,
            CLOSE_ICON_PX,
            (
                (slot.close_center_x() - CLOSE_ICON_PX as f32 / 2.0) as u32,
                row_top + 4 + (CHROME_ROW_PX - 4 - CLOSE_ICON_PX - UNDERLINE_PX) / 2 + 1,
            ),
            close_color,
        );
    }
}

#[cfg(test)]
#[path = "../../tests/unit/chrome_paint_tests.rs"]
mod tests;
