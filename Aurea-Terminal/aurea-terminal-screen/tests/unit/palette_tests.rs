// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-screen/src/palette.rs.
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
