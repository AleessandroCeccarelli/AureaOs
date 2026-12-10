// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Terminal colors independent of any renderer or display color space.

/// A terminal color before theme and display-profile resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TerminalColor {
    /// Resolve through the terminal's active theme.
    #[default]
    Default,
    /// Standard or extended 256-color palette index.
    Indexed(u8),
    /// Explicit sRGB 24-bit color from an ANSI sequence.
    Rgb { red: u8, green: u8, blue: u8 },
}
