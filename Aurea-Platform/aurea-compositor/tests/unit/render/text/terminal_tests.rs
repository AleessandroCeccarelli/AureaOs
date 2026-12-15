// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/render/text/terminal.rs.
use super::*;
    #[test]
    fn rejects_invalid_canvas_before_touching_pixels() {
        let mut pixels = vec![0; 4];
        let result = draw_terminal_snapshot(
            &mut pixels,
            0,
            1,
            &aurea_terminal_screen::TerminalScreen::new(1, 1, 0)
                .unwrap()
                .render_snapshot(),
            &TerminalRenderLayout::new(
                &aurea_terminal_screen::TerminalScreen::new(1, 1, 0)
                    .unwrap()
                    .render_snapshot(),
                &aurea_terminal_screen::TerminalViewport::new(),
                aurea_terminal_screen::TerminalCellMetrics::new(8.0, 16.0, 12.0).unwrap(),
                0,
                0,
                8,
                16,
            )
            .unwrap(),
            &TerminalPalette::default(),
            14.0,
            None,
            None,
        );
        assert!(result.is_err());
        assert_eq!(pixels, vec![0; 4]);
    }
    #[test]
    fn synthetic_italic_transform_preserves_canvas_bounds() {
        let metrics = fontdue::Metrics {
            xmin: 0,
            ymin: 0,
            width: 2,
            height: 2,
            advance_width: 2.0,
            advance_height: 0.0,
            bounds: fontdue::OutlineBounds {
                xmin: 0.0,
                ymin: 0.0,
                width: 2.0,
                height: 2.0,
            },
        };
        let mut pixels = vec![0; 4 * 4 * 4];
        blend_slanted_glyph(
            &mut pixels,
            4,
            4,
            &metrics,
            &[255, 255, 255, 255],
            0,
            2,
            [255, 255, 255],
        );
        assert!(pixels.as_chunks::<4>().0.iter().any(|pixel| pixel[3] > 0));
        assert_eq!(pixels.len(), 64);
    }

    #[test]
    fn resolves_source_code_pro_files_as_distinct_weights() {
        assert_ne!(REGULAR_FONT, BOLD_FONT);
        assert!(REGULAR_FONT.ends_with("SourceCodePro-Regular.ttf"));
        assert!(BOLD_FONT.ends_with("SourceCodePro-Bold.ttf"));
    }
