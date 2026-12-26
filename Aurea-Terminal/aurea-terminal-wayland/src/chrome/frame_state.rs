// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! What the compositor told the window about its state, as far as the
//! client-side frame is concerned.

/// Corner radius of a floating window, in logical pixels.
pub const CORNER_RADIUS: u32 = 8;
/// Thickness of the invisible resize border, in logical pixels.
pub const RESIZE_BORDER: f64 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameState {
    /// Terminal draws the window controls and handles move and resize itself;
    /// false when the compositor decorates the window.
    pub client_side: bool,
    pub maximized: bool,
    pub fullscreen: bool,
    pub tiled: bool,
}

impl Default for FrameState {
    fn default() -> Self {
        Self {
            client_side: true,
            maximized: false,
            fullscreen: false,
            tiled: false,
        }
    }
}

impl FrameState {
    /// A floating window with its own frame has rounded corners.
    pub fn rounded(&self) -> bool {
        self.client_side && !self.maximized && !self.fullscreen && !self.tiled
    }

    pub fn shows_caption(&self) -> bool {
        self.client_side && !self.fullscreen
    }

    pub fn resizable_by_edge(&self) -> bool {
        self.client_side && !self.maximized && !self.fullscreen && !self.tiled
    }

    /// Empty chrome moves the window only when Terminal owns the frame.
    pub fn drags_from_chrome(&self) -> bool {
        self.client_side && !self.fullscreen
    }
}

#[cfg(test)]
#[path = "../../tests/unit/chrome_frame_state_tests.rs"]
mod tests;
