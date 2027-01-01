// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use std::fmt;

/// Why a font could not be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextError {
    /// The size is zero, negative, not a number or absurdly large.
    InvalidSize,
    /// The font data is damaged or of a kind that cannot be used.
    InvalidFont,
    /// The system has no usable interface font.
    NoSystemFont,
    /// A complete grapheme could not be resolved through the shared catalog.
    FontResolutionFailed,
}

impl fmt::Display for TextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidSize => "the font size is outside the supported range",
            Self::InvalidFont => "the font data is damaged or unsupported",
            Self::NoSystemFont => "no interface font is installed",
            Self::FontResolutionFailed => {
                "the shared font catalog could not resolve a text grapheme"
            }
        })
    }
}

impl std::error::Error for TextError {}
