// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Floating card surface shared by overlays and dropdown menus.

use super::canvas::Canvas;
use super::flatten;
use crate::{Color, TerminalPalette};

pub const CARD_RADIUS: u32 = 12;

/// Rounded card with a soft shadow, a hairline border and the window surface color.
pub fn paint_card(
    canvas: &mut Canvas<'_>,
    (x, y, w, h): (u32, u32, u32, u32),
    radius: u32,
    palette: TerminalPalette,
) {
    for spread in (1..=8u32).rev() {
        canvas.fill_rounded(
            (
                x.saturating_sub(spread),
                y.saturating_sub(spread / 2),
                w + 2 * spread,
                h + 2 * spread,
            ),
            radius + spread,
            Color::rgb(0, 0, 0),
            5,
        );
    }
    let border = flatten(palette.border, palette.tab_active);
    canvas.fill_rounded((x, y, w, h), radius, border, 255);
    canvas.fill_rounded(
        (x + 1, y + 1, w - 2, h - 2),
        radius - 1,
        palette.tab_active,
        255,
    );
}
