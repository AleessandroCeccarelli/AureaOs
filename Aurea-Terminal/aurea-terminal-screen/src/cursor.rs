// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Terminal cursor position and presentation state.

/// Zero-based cursor coordinates in the active terminal grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    pub row: usize,
    pub column: usize,
    pub visible: bool,
    pub wrap_pending: bool,
}

impl Cursor {
    pub const fn new() -> Self {
        Self {
            row: 0,
            column: 0,
            visible: true,
            wrap_pending: false,
        }
    }
}

impl Default for Cursor {
    fn default() -> Self {
        Self::new()
    }
}
