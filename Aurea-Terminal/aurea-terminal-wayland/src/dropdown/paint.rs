// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal dropdown menus
// Copyright (C) 2026 Alessandro Ceccarelli

//! Draws an open dropdown with theme tokens and the UI font.

use super::items::DropdownEntry;
use super::layout::{DropdownLayout, SEPARATOR_HEIGHT};
use crate::TerminalPalette;
use crate::chrome::{Canvas, ChromeIcon, IconCache, draw_icon, flatten, paint_card};
use crate::font_backend::UiFont;

const ROW_INSET: u32 = 6;
const CHECK_PX: u32 = 16;

fn rgb(color: crate::Color) -> (u8, u8, u8) {
    (color.red, color.green, color.blue)
}

pub fn paint_dropdown(
    bytes: &mut [u8],
    (width, scale): (u32, u32),
    palette: TerminalPalette,
    layout: &DropdownLayout,
    entries: &[DropdownEntry],
    hovered: Option<usize>,
    (font, icons): (&mut UiFont, &mut IconCache),
) {
    let mut canvas = Canvas::new(bytes, width, scale);
    paint_card(
        &mut canvas,
        (layout.x, layout.y, layout.width, layout.height),
        palette,
    );
    for (index, (entry, &(top, height))) in entries.iter().zip(&layout.rows).enumerate() {
        match entry {
            DropdownEntry::Separator => {
                let line = flatten(palette.border, palette.tab_active);
                canvas.fill(
                    layout.x + 12,
                    top + SEPARATOR_HEIGHT / 2,
                    layout.width - 24,
                    1,
                    line,
                );
            }
            DropdownEntry::Item {
                label,
                shortcut,
                checked,
                ..
            } => {
                if hovered == Some(index) {
                    canvas.fill_rounded(
                        (
                            layout.x + ROW_INSET,
                            top,
                            layout.width - 2 * ROW_INSET,
                            height,
                        ),
                        crate::theme::control_radius_px(),
                        flatten(palette.control_hover, palette.tab_active),
                        255,
                    );
                }
                let baseline = top as i32
                    + ((height as f32 - font.line_height()) / 2.0 + font.ascent()).round() as i32;
                let left = (layout.x + 18) as f32;
                font.draw(
                    canvas.bytes,
                    width,
                    (left, baseline),
                    label,
                    rgb(palette.text_primary),
                );
                if *checked {
                    let side = CHECK_PX;
                    draw_icon(
                        &mut canvas,
                        icons,
                        ChromeIcon::Check,
                        side,
                        (
                            layout.x + layout.width - 18 - side,
                            top + (height.saturating_sub(side)) / 2,
                        ),
                        palette.text_primary,
                    );
                }
                if let Some(hint) = shortcut {
                    let right = (layout.x + layout.width - 18) as f32 - font.measure(hint);
                    font.draw(
                        canvas.bytes,
                        width,
                        (right, baseline),
                        hint,
                        rgb(palette.text_secondary),
                    );
                }
            }
        }
    }
}
