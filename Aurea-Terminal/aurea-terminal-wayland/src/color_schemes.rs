// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal colour schemes
// Copyright (C) 2026 Alessandro Ceccarelli

//! Canvas colours of the schemes the user can pick. The `Aurea` scheme has no
//! entry here: it is derived from the system theme tokens in `theme.rs`.
//! Values are the published ones of each scheme (Windows Terminal "Campbell",
//! Ethan Schoonover's Solarized).

use aurea_terminal_runtime::TerminalColorScheme;

use crate::Color;

/// Colours one scheme gives to the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchemeColors {
    pub background: Color,
    pub foreground: Color,
    pub cursor: Color,
    pub selection: Color,
    /// Text colour on top of the selection.
    pub selection_text: Color,
    /// ANSI colours 0–15: normal black…white, then the bright row.
    pub ansi: [Color; 16],
}

const fn rgb(red: u8, green: u8, blue: u8) -> Color {
    Color::rgb(red, green, blue)
}

const fn rgba(red: u8, green: u8, blue: u8, alpha: u8) -> Color {
    Color::rgba(red, green, blue, alpha)
}

const CAMPBELL: SchemeColors = SchemeColors {
    background: rgb(12, 12, 12),
    foreground: rgb(204, 204, 204),
    cursor: rgb(255, 255, 255),
    selection: rgba(255, 255, 255, 80),
    selection_text: rgb(255, 255, 255),
    ansi: [
        rgb(12, 12, 12),
        rgb(197, 15, 31),
        rgb(19, 161, 14),
        rgb(193, 156, 0),
        rgb(0, 55, 218),
        rgb(136, 23, 152),
        rgb(58, 150, 221),
        rgb(204, 204, 204),
        rgb(118, 118, 118),
        rgb(231, 72, 86),
        rgb(22, 198, 12),
        rgb(249, 241, 165),
        rgb(59, 120, 255),
        rgb(180, 0, 158),
        rgb(97, 214, 214),
        rgb(242, 242, 242),
    ],
};

const SOLARIZED_DARK: SchemeColors = SchemeColors {
    background: rgb(0, 43, 54),
    foreground: rgb(131, 148, 150),
    cursor: rgb(147, 161, 161),
    selection: rgba(7, 54, 66, 255),
    selection_text: rgb(147, 161, 161),
    ansi: SOLARIZED_ANSI,
};

const SOLARIZED_LIGHT: SchemeColors = SchemeColors {
    background: rgb(253, 246, 227),
    foreground: rgb(101, 123, 131),
    cursor: rgb(88, 110, 117),
    selection: rgba(238, 232, 213, 255),
    selection_text: rgb(88, 110, 117),
    ansi: SOLARIZED_ANSI,
};

/// Solarized names the same sixteen accents for both variants.
const SOLARIZED_ANSI: [Color; 16] = [
    rgb(7, 54, 66),
    rgb(220, 50, 47),
    rgb(133, 153, 0),
    rgb(181, 137, 0),
    rgb(38, 139, 210),
    rgb(211, 54, 130),
    rgb(42, 161, 152),
    rgb(238, 232, 213),
    rgb(0, 43, 54),
    rgb(203, 75, 22),
    rgb(88, 110, 117),
    rgb(101, 123, 131),
    rgb(131, 148, 150),
    rgb(108, 113, 196),
    rgb(147, 161, 161),
    rgb(253, 246, 227),
];

/// Colours of `scheme`, or `None` for `Aurea`, which follows the system theme.
pub fn scheme_colors(scheme: TerminalColorScheme) -> Option<SchemeColors> {
    match scheme {
        TerminalColorScheme::Aurea => None,
        TerminalColorScheme::Campbell => Some(CAMPBELL),
        TerminalColorScheme::SolarizedDark => Some(SOLARIZED_DARK),
        TerminalColorScheme::SolarizedLight => Some(SOLARIZED_LIGHT),
    }
}

#[cfg(test)]
#[path = "../tests/unit/color_schemes_tests.rs"]
mod tests;
