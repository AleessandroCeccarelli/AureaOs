// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Reads the `xdg_toplevel` state array and combines it with the decoration
//! mode into the frame the window has to draw.

use crate::chrome::FrameState;

const MAXIMIZED: u32 = 1;
const FULLSCREEN: u32 = 2;
const TILED_LEFT: u32 = 5;
const TILED_BOTTOM: u32 = 8;

/// State flags of the last configure.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ToplevelStates {
    pub maximized: bool,
    pub fullscreen: bool,
    pub tiled: bool,
}

impl ToplevelStates {
    /// Parse the native-endian `u32` array of `xdg_toplevel.configure`.
    pub fn parse(bytes: &[u8]) -> Self {
        let mut states = Self::default();
        for chunk in bytes.chunks_exact(4) {
            let value = u32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            match value {
                MAXIMIZED => states.maximized = true,
                FULLSCREEN => states.fullscreen = true,
                TILED_LEFT..=TILED_BOTTOM => states.tiled = true,
                _ => {}
            }
        }
        states
    }

    /// The frame to draw; `server_side` when the compositor decorates.
    pub fn frame(self, server_side: bool) -> FrameState {
        FrameState {
            client_side: !server_side,
            maximized: self.maximized,
            fullscreen: self.fullscreen,
            tiled: self.tiled,
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/host_window_state_tests.rs"]
mod tests;
