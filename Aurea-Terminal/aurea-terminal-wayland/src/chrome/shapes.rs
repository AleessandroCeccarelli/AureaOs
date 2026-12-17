// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shapes the cell grid cannot express, painted on ARGB8888 chrome pixels:
//! the divider under the menu row, and for the active tab rounded top corners
//! plus the accent underline.

use super::{CHROME_ROW_PX, TabLayout, flatten};
use crate::{Color, TerminalPalette};

const TAB_RADIUS: u32 = 9;
const UNDERLINE_PX: u32 = 3;

struct Canvas<'a> {
    bytes: &'a mut [u8],
    width: u32,
}

impl Canvas<'_> {
    fn put(&mut self, x: u32, y: u32, color: Color) {
        let offset = ((y * self.width + x) * 4) as usize;
        if let Some(pixel) = self.bytes.get_mut(offset..offset + 4) {
            pixel.copy_from_slice(&[color.blue, color.green, color.red, 255]);
        }
    }

    fn fill(&mut self, x: u32, y: u32, w: u32, h: u32, color: Color) {
        for row in y..y + h {
            for column in x..(x + w).min(self.width) {
                self.put(column, row, color);
            }
        }
    }

    /// Replace the part of the corner square outside the quarter circle.
    fn round_top_corners(&mut self, x: u32, y: u32, w: u32, radius: u32, outside: Color) {
        for dy in 0..radius {
            for dx in 0..radius {
                let (fx, fy) = (radius - dx, radius - dy);
                if fx * fx + fy * fy > radius * radius {
                    self.put(x + dx, y + dy, outside);
                    self.put(x + w - 1 - dx, y + dy, outside);
                }
            }
        }
    }
}

/// Decorate chrome pixels of `width` pixels; `cell_width` maps columns to x.
pub fn decorate_chrome<I>(
    bytes: &mut [u8],
    width: u32,
    cell_width: u32,
    tabs: &TabLayout<I>,
    palette: TerminalPalette,
) {
    let mut canvas = Canvas { bytes, width };
    canvas.fill(
        0,
        CHROME_ROW_PX - 1,
        width,
        1,
        flatten(palette.control_hover, palette.toolbar),
    );
    for slot in tabs.slots.iter().filter(|slot| slot.active) {
        let x = slot.start as u32 * cell_width;
        let w = (slot.end - slot.start) as u32 * cell_width;
        canvas.round_top_corners(x, CHROME_ROW_PX, w, TAB_RADIUS, palette.tab_strip);
        canvas.fill(
            x,
            2 * CHROME_ROW_PX - UNDERLINE_PX,
            w,
            UNDERLINE_PX,
            palette.accent,
        );
    }
}

#[cfg(test)]
#[path = "../../tests/unit/chrome_shapes_tests.rs"]
mod tests;
