// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-screen/src/layout.rs.
use super::*;
    use crate::TerminalScreen;
    use aurea_terminal_vt::VtAction;
    fn snapshot(text: &str, columns: usize) -> TerminalRenderSnapshot {
        let mut screen = TerminalScreen::new(2, columns, 4).unwrap();
        for ch in text.chars() {
            screen.apply(&VtAction::Print(ch));
        }
        screen.render_snapshot()
    }
    #[test]
    fn positions_cells_on_a_fixed_pixel_grid() {
        let snap = snapshot("abc", 8);
        let viewport = TerminalViewport::new();
        let metrics = TerminalCellMetrics::new(9.0, 18.0, 14.0).unwrap();
        let layout = TerminalRenderLayout::new(&snap, &viewport, metrics, 10, 20, 90, 36).unwrap();
        assert_eq!(
            layout.placements()[0].bounds,
            TerminalPixelRect {
                x: 10,
                y: 20,
                width: 9,
                height: 18
            }
        );
        assert_eq!(layout.placements()[1].bounds.x, 19);
        assert_eq!(layout.content_bounds().width, 72);
    }
    #[test]
    fn wide_graphemes_occupy_two_columns_once() {
        let snap = snapshot("界x", 8);
        let layout = TerminalRenderLayout::new(
            &snap,
            &TerminalViewport::new(),
            TerminalCellMetrics::new(8.0, 16.0, 12.0).unwrap(),
            0,
            0,
            64,
            32,
        )
        .unwrap();
        assert_eq!(layout.placements()[0].column_span, 2);
        assert_eq!(layout.placements()[1].column, 2);
    }
    #[test]
    fn partial_cell_edges_are_clipped_without_fractional_columns() {
        let snap = snapshot("abc", 8);
        let layout = TerminalRenderLayout::new(
            &snap,
            &TerminalViewport::new(),
            TerminalCellMetrics::new(8.5, 17.0, 13.0).unwrap(),
            0,
            0,
            25,
            34,
        )
        .unwrap();
        assert_eq!(
            layout
                .placements()
                .iter()
                .filter(|placement| placement.history_row == 0)
                .count(),
            2
        );
    }
    #[test]
    fn hit_test_maps_pointer_pixels_to_history_cell_coordinates() {
        let snap = snapshot("abc", 8);
        let layout = TerminalRenderLayout::new(
            &snap,
            &TerminalViewport::new(),
            TerminalCellMetrics::new(8.0, 16.0, 12.0).unwrap(),
            10,
            20,
            64,
            32,
        )
        .unwrap();

        assert_eq!(layout.hit_test(10, 20), Some(SelectionPoint::new(0, 0)));
        assert_eq!(layout.hit_test(25, 35), Some(SelectionPoint::new(0, 1)));
        assert_eq!(layout.hit_test(9, 20), None);
        assert_eq!(layout.hit_test(10, 52), None);
    }

    #[test]
    fn hit_test_maps_both_halves_of_wide_grapheme_to_its_leading_cell() {
        let snap = snapshot("界x", 8);
        let layout = TerminalRenderLayout::new(
            &snap,
            &TerminalViewport::new(),
            TerminalCellMetrics::new(8.0, 16.0, 12.0).unwrap(),
            0,
            0,
            64,
            32,
        )
        .unwrap();

        assert_eq!(layout.hit_test(1, 1), Some(SelectionPoint::new(0, 0)));
        assert_eq!(layout.hit_test(15, 1), Some(SelectionPoint::new(0, 0)));
        assert_eq!(layout.hit_test(16, 1), Some(SelectionPoint::new(0, 2)));
    }

    #[test]
    fn rejects_invalid_metrics_and_too_small_viewports() {
        assert_eq!(
            TerminalCellMetrics::new(0.0, 16.0, 12.0),
            Err(TerminalLayoutError::InvalidCellMetrics)
        );
        let snap = snapshot("x", 8);
        assert_eq!(
            TerminalRenderLayout::new(
                &snap,
                &TerminalViewport::new(),
                TerminalCellMetrics::new(16.0, 16.0, 12.0).unwrap(),
                0,
                0,
                4,
                4
            ),
            Err(TerminalLayoutError::InvalidViewport)
        );
    }
