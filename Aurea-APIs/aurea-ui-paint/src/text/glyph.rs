// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

/// Rasterized glyph data, either a coverage mask or premultiplied color pixels.
pub(super) struct Glyph {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) pixels: Vec<u8>,
    pub(super) colored: bool,
}
