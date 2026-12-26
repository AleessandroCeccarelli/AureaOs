// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! The three window controls at the right end of the menu row.

use super::CHROME_ROW_PX;

/// Width of one control, as wide as the menu row is tall would be square; the
/// Windows 11 caption buttons are wider than tall.
pub const CAPTION_BUTTON_WIDTH: f32 = 46.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptionButton {
    Minimize,
    Maximize,
    Close,
}

impl CaptionButton {
    /// Left to right.
    pub const ORDERED: [Self; 3] = [Self::Minimize, Self::Maximize, Self::Close];
}

/// Placement of the controls for a window of `width` logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaptionLayout {
    width: f32,
}

impl CaptionLayout {
    pub fn compute(width: u32) -> Self {
        Self {
            width: width as f32,
        }
    }

    /// Left edge of the first control; the menu row is free of controls before it.
    pub fn left(&self) -> f32 {
        self.width - CAPTION_BUTTON_WIDTH * CaptionButton::ORDERED.len() as f32
    }

    /// (left, right) of `button`.
    pub fn span(&self, button: CaptionButton) -> (f32, f32) {
        let index = CaptionButton::ORDERED
            .iter()
            .position(|&candidate| candidate == button)
            .unwrap_or(0);
        let left = self.left() + CAPTION_BUTTON_WIDTH * index as f32;
        (left, left + CAPTION_BUTTON_WIDTH)
    }

    /// The control under (`x`, `y`), both logical.
    pub fn hit(&self, x: f32, y: f32) -> Option<CaptionButton> {
        if !(0.0..CHROME_ROW_PX as f32).contains(&y) {
            return None;
        }
        CaptionButton::ORDERED.into_iter().find(|&button| {
            let (left, right) = self.span(button);
            x >= left && x < right
        })
    }
}

#[cfg(test)]
#[path = "../../tests/unit/chrome_caption_tests.rs"]
mod tests;
