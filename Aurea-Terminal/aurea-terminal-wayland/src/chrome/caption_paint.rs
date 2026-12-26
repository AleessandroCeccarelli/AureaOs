// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Draws the window controls over the menu row.

use super::CHROME_ROW_PX;
use super::canvas::Canvas;
use super::caption::{CAPTION_BUTTON_WIDTH, CaptionButton, CaptionLayout};
use super::flatten;
use super::icon_paint::draw_icon;
use super::icon_raster::IconCache;
use super::icon_source::ChromeIcon;
use crate::{Color, TerminalPalette};

const ICON_PX: u32 = 16;
const CLOSE_HOVER: Color = Color::rgb(196, 43, 28);
const CLOSE_PRESSED: Color = Color::rgb(176, 36, 24);
const CLOSE_ICON_HOVER: Color = Color::rgb(255, 255, 255);

/// What the pointer is doing to the controls.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CaptionInteraction {
    pub hovered: Option<CaptionButton>,
    pub pressed: Option<CaptionButton>,
    pub maximized: bool,
}

/// Paint the controls into `bytes` (ARGB8888, device `width`, `scale`).
pub fn paint_caption(
    bytes: &mut [u8],
    (width, scale): (u32, u32),
    palette: TerminalPalette,
    interaction: CaptionInteraction,
    icons: &mut IconCache,
) {
    let mut canvas = Canvas::new(bytes, width, scale);
    let layout = CaptionLayout::compute(width.div_ceil(scale.max(1)));
    for button in CaptionButton::ORDERED {
        let (left, _) = layout.span(button);
        let active = interaction.hovered == Some(button);
        let pressed = active && interaction.pressed == Some(button);
        let close = button == CaptionButton::Close;
        let background = match (pressed, active, close) {
            (true, _, true) => Some(CLOSE_PRESSED),
            (false, true, true) => Some(CLOSE_HOVER),
            (true, _, false) => Some(flatten(palette.control_pressed, palette.toolbar)),
            (false, true, false) => Some(flatten(palette.control_hover, palette.toolbar)),
            _ => None,
        };
        let left = left as u32;
        let width_px = CAPTION_BUTTON_WIDTH as u32;
        // The menu row ends with a one pixel separator that the control leaves.
        let height = CHROME_ROW_PX - 1;
        canvas.fill(
            left,
            0,
            width_px,
            height,
            background.unwrap_or(palette.toolbar),
        );
        let icon = match button {
            CaptionButton::Minimize => ChromeIcon::Minimize,
            CaptionButton::Maximize if interaction.maximized => ChromeIcon::Restore,
            CaptionButton::Maximize => ChromeIcon::Maximize,
            CaptionButton::Close => ChromeIcon::CloseTab,
        };
        let tint = if close && active {
            CLOSE_ICON_HOVER
        } else {
            palette.text_primary
        };
        draw_icon(
            &mut canvas,
            icons,
            icon,
            ICON_PX,
            (left + (width_px - ICON_PX) / 2, (height - ICON_PX) / 2),
            tint,
        );
    }
}

#[cfg(test)]
#[path = "../../tests/unit/chrome_caption_paint_tests.rs"]
mod tests;
