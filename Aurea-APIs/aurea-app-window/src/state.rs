// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window
// Copyright (C) 2026 Alessandro Ceccarelli

const MAXIMIZED: u32 = 1;
const FULLSCREEN: u32 = 2;
const TILED_LEFT: u32 = 5;
const TILED_BOTTOM: u32 = 8;

/// The state of the window as the compositor last configured it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowState {
    pub maximized: bool,
    pub fullscreen: bool,
    pub tiled: bool,
    /// The compositor draws the title bar and borders. When `false` the
    /// application draws its own frame (caption buttons, resize border).
    pub server_side_frame: bool,
}

impl WindowState {
    /// Reads the native-endian `u32` array of `xdg_toplevel.configure`.
    pub fn from_xdg_states(bytes: &[u8], server_side_frame: bool) -> Self {
        let mut state = Self {
            server_side_frame,
            ..Self::default()
        };
        for chunk in bytes.chunks_exact(4) {
            match u32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) {
                MAXIMIZED => state.maximized = true,
                FULLSCREEN => state.fullscreen = true,
                TILED_LEFT..=TILED_BOTTOM => state.tiled = true,
                _ => {}
            }
        }
        state
    }

    /// Whether the application has to draw the window frame itself.
    pub const fn draws_own_frame(self) -> bool {
        !self.server_side_frame
    }

    /// Whether the corners are rounded: not when the window fills or touches
    /// the screen.
    pub const fn has_rounded_corners(self) -> bool {
        !(self.maximized || self.fullscreen || self.tiled)
    }
}
