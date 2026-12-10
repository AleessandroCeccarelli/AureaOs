// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Theme-aware ANSI color and cell-style resolution for terminal presentation.

use crate::{CellAttributes, TerminalColor, UnderlineStyle};

/// RGBA color in the compositor's straight-alpha sRGB input space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalRgba {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
}

impl TerminalRgba {
    pub const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self {
            red,
            green,
            blue,
            alpha: 255,
        }
    }
    pub const fn with_alpha(mut self, alpha: u8) -> Self {
        self.alpha = alpha;
        self
    }
}

/// Theme colors used when a cell requests the terminal's default colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalPalette {
    pub foreground: TerminalRgba,
    pub background: TerminalRgba,
    pub cursor: TerminalRgba,
    pub selection_foreground: TerminalRgba,
    pub selection_background: TerminalRgba,
    pub ansi: [TerminalRgba; 16],
}

impl Default for TerminalPalette {
    fn default() -> Self {
        Self {
            foreground: TerminalRgba::rgb(230, 232, 238),
            background: TerminalRgba::rgb(20, 22, 28),
            cursor: TerminalRgba::rgb(232, 235, 242),
            selection_foreground: TerminalRgba::rgb(255, 255, 255),
            selection_background: TerminalRgba::rgb(55, 92, 145).with_alpha(210),
            ansi: [
                TerminalRgba::rgb(40, 42, 54),
                TerminalRgba::rgb(255, 85, 85),
                TerminalRgba::rgb(80, 200, 120),
                TerminalRgba::rgb(241, 196, 15),
                TerminalRgba::rgb(80, 150, 255),
                TerminalRgba::rgb(190, 110, 220),
                TerminalRgba::rgb(80, 200, 200),
                TerminalRgba::rgb(220, 222, 230),
                TerminalRgba::rgb(98, 102, 118),
                TerminalRgba::rgb(255, 110, 110),
                TerminalRgba::rgb(110, 230, 145),
                TerminalRgba::rgb(255, 215, 90),
                TerminalRgba::rgb(115, 175, 255),
                TerminalRgba::rgb(215, 145, 245),
                TerminalRgba::rgb(110, 225, 225),
                TerminalRgba::rgb(255, 255, 255),
            ],
        }
    }
}

impl TerminalPalette {
    /// Resolve default, 16-color, 256-color and truecolor ANSI values.
    pub fn resolve(&self, color: TerminalColor, foreground: bool) -> TerminalRgba {
        match color {
            TerminalColor::Default => {
                if foreground {
                    self.foreground
                } else {
                    self.background
                }
            }
            TerminalColor::Rgb { red, green, blue } => TerminalRgba::rgb(red, green, blue),
            TerminalColor::Indexed(index @ 0..=15) => self.ansi[index as usize],
            TerminalColor::Indexed(index @ 16..=231) => {
                let value = u16::from(index - 16);
                let channel = |step: u16| -> u8 {
                    let level = (value / step) % 6;
                    if level == 0 {
                        0
                    } else {
                        (55 + level * 40) as u8
                    }
                };
                TerminalRgba::rgb(channel(36), channel(6), channel(1))
            }
            TerminalColor::Indexed(index @ 232..=255) => {
                let gray = 8 + (index - 232) * 10;
                TerminalRgba::rgb(gray, gray, gray)
            }
        }
    }

    /// Resolve rendition attributes, including inverse, faint and hidden text.
    pub fn resolve_style(&self, attributes: CellAttributes) -> ResolvedCellStyle {
        let mut foreground = self.resolve(attributes.foreground, true);
        let mut background = self.resolve(attributes.background, false);
        if attributes.inverse {
            std::mem::swap(&mut foreground, &mut background);
        }
        if attributes.faint {
            foreground.alpha /= 2;
        }
        ResolvedCellStyle {
            foreground,
            background,
            bold: attributes.bold,
            italic: attributes.italic,
            underline: attributes.underline,
            strike: attributes.strike,
            hidden: attributes.hidden,
        }
    }
}

/// Fully resolved style for one terminal cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedCellStyle {
    pub foreground: TerminalRgba,
    pub background: TerminalRgba,
    pub bold: bool,
    pub italic: bool,
    pub underline: UnderlineStyle,
    pub strike: bool,
    pub hidden: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolves_default_theme_colors() {
        let p = TerminalPalette::default();
        assert_eq!(p.resolve(TerminalColor::Default, true), p.foreground);
        assert_eq!(p.resolve(TerminalColor::Default, false), p.background);
    }
    #[test]
    fn resolves_xterm_cube_and_grayscale_boundaries() {
        let p = TerminalPalette::default();
        assert_eq!(
            p.resolve(TerminalColor::Indexed(16), true),
            TerminalRgba::rgb(0, 0, 0)
        );
        assert_eq!(
            p.resolve(TerminalColor::Indexed(196), true),
            TerminalRgba::rgb(255, 0, 0)
        );
        assert_eq!(
            p.resolve(TerminalColor::Indexed(232), true),
            TerminalRgba::rgb(8, 8, 8)
        );
        assert_eq!(
            p.resolve(TerminalColor::Indexed(255), true),
            TerminalRgba::rgb(238, 238, 238)
        );
    }
    #[test]
    fn truecolor_is_preserved_exactly() {
        let p = TerminalPalette::default();
        assert_eq!(
            p.resolve(
                TerminalColor::Rgb {
                    red: 12,
                    green: 34,
                    blue: 56
                },
                true
            ),
            TerminalRgba::rgb(12, 34, 56)
        );
    }
    #[test]
    fn inverse_swaps_colors_and_faint_reduces_foreground_alpha() {
        let p = TerminalPalette::default();
        let style = p.resolve_style(CellAttributes {
            inverse: true,
            faint: true,
            ..Default::default()
        });
        assert_eq!(style.foreground, p.background.with_alpha(127));
        assert_eq!(style.background, p.foreground);
    }
    #[test]
    fn hidden_and_decoration_attributes_survive_resolution() {
        let p = TerminalPalette::default();
        let style = p.resolve_style(CellAttributes {
            hidden: true,
            bold: true,
            italic: true,
            strike: true,
            underline: UnderlineStyle::Curly,
            ..Default::default()
        });
        assert!(style.hidden && style.bold && style.italic && style.strike);
        assert_eq!(style.underline, UnderlineStyle::Curly);
    }
}
