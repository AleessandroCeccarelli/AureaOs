// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Places the chrome icons on ARGB8888 pixels.

use super::icon_raster::IconCache;
use super::icon_source::ChromeIcon;
use super::{CHROME_ROW_PX, MenuLayout, TabLayout, flatten};
use crate::{Color, TerminalPalette};

const TAB_ICON_PX: u32 = 20;
const CLOSE_ICON_PX: u32 = 14;
const NEW_TAB_ICON_PX: u32 = 16;
const NEW_TAB_BUTTON_PX: u32 = 30;

fn blend(dst: &mut [u8], red: u32, green: u32, blue: u32, alpha: u32) {
    for (channel, value) in [(0, blue), (1, green), (2, red)] {
        dst[channel] = ((u32::from(dst[channel]) * (255 - alpha) + value * 255 * alpha / 255) / 255)
            .min(255) as u8;
    }
}

/// Draw `icon` with its top-left corner at (`x`, `y`).
fn draw_icon(
    bytes: &mut [u8],
    width: u32,
    cache: &mut IconCache,
    icon: ChromeIcon,
    size: u32,
    (x, y): (u32, u32),
    tint: Color,
) {
    let Some(raster) = cache.get(icon, size) else {
        return;
    };
    for row in 0..size {
        for column in 0..size {
            let source = ((row * size + column) * 4) as usize;
            let pixel = &raster[source..source + 4];
            let alpha = u32::from(pixel[3]);
            if alpha == 0 || x + column >= width {
                continue;
            }
            let offset = (((y + row) * width + x + column) * 4) as usize;
            let Some(dst) = bytes.get_mut(offset..offset + 4) else {
                continue;
            };
            if icon.is_tinted() {
                blend(
                    dst,
                    u32::from(tint.red),
                    u32::from(tint.green),
                    u32::from(tint.blue),
                    alpha,
                );
            } else {
                // Premultiplied source over opaque destination.
                for (channel, index) in [(0, 2), (1, 1), (2, 0)] {
                    let covered = u32::from(dst[channel]) * (255 - alpha) / 255;
                    dst[channel] = (covered + u32::from(pixel[index])).min(255) as u8;
                }
            }
        }
    }
}

fn fill_circle(bytes: &mut [u8], width: u32, center: (f32, f32), radius: f32, color: Color) {
    let (cx, cy) = center;
    let (x0, y0) = ((cx - radius - 1.0) as u32, (cy - radius - 1.0) as u32);
    let span = (radius * 2.0) as u32 + 3;
    for y in y0..y0 + span {
        for x in x0..(x0 + span).min(width) {
            let distance = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            let coverage = (radius + 0.5 - distance).clamp(0.0, 1.0);
            let offset = ((y * width + x) * 4) as usize;
            if coverage > 0.0
                && let Some(dst) = bytes.get_mut(offset..offset + 4)
            {
                blend(
                    dst,
                    u32::from(color.red),
                    u32::from(color.green),
                    u32::from(color.blue),
                    (coverage * 255.0) as u32,
                );
            }
        }
    }
}

/// Icon positions follow the same column grid as the cell text.
pub fn paint_chrome_icons<I>(
    bytes: &mut [u8],
    width: u32,
    cell_width: u32,
    menu: &MenuLayout,
    tabs: &TabLayout<I>,
    palette: TerminalPalette,
    cache: &mut IconCache,
) {
    let center_y = |size: u32, row: u32| row * CHROME_ROW_PX + (CHROME_ROW_PX - size) / 2;

    let button_x = (menu.new_tab_start as f32 + 1.5) * cell_width as f32;
    let button_y = CHROME_ROW_PX as f32 / 2.0;
    fill_circle(
        bytes,
        width,
        (button_x, button_y),
        NEW_TAB_BUTTON_PX as f32 / 2.0,
        flatten(palette.control_hover, palette.toolbar),
    );
    draw_icon(
        bytes,
        width,
        cache,
        ChromeIcon::NewTab,
        NEW_TAB_ICON_PX,
        (
            (button_x - NEW_TAB_ICON_PX as f32 / 2.0) as u32,
            center_y(NEW_TAB_ICON_PX, 0),
        ),
        palette.text_primary,
    );

    for slot in &tabs.slots {
        let start_x = slot.start as u32 * cell_width;
        draw_icon(
            bytes,
            width,
            cache,
            ChromeIcon::Terminal,
            TAB_ICON_PX,
            (start_x + cell_width, center_y(TAB_ICON_PX, 1)),
            palette.text_primary,
        );
        let close_x = (slot.close_column() as u32 * cell_width + cell_width / 2)
            .saturating_sub(CLOSE_ICON_PX / 2);
        draw_icon(
            bytes,
            width,
            cache,
            ChromeIcon::CloseTab,
            CLOSE_ICON_PX,
            (close_x, center_y(CLOSE_ICON_PX, 1)),
            palette.text_secondary,
        );
    }
}
