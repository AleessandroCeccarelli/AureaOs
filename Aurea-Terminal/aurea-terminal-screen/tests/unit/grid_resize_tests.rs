// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-screen/src/grid.rs.
use super::*;
    use crate::CellWidth;

    fn write_line(grid: &mut Grid, text: &str) {
        for character in text.chars() {
            if character == '\n' {
                grid.line_feed();
                grid.carriage_return();
            } else {
                grid.write_char(character);
            }
        }
    }

    fn row_text(grid: &Grid, row: usize) -> String {
        grid.cells[row * grid.columns..(row + 1) * grid.columns]
            .iter()
            .filter(|cell| cell.width != CellWidth::Continuation)
            .map(|cell| cell.text.as_str())
            .collect::<String>()
            .trim_end()
            .to_owned()
    }

    #[test]
    fn emoji_modifier_is_kept_in_one_double_width_cell() {
        let mut grid = Grid::new(1, 8, 0).unwrap();
        write_line(&mut grid, "👍🏽");
        assert_eq!(grid.cell(0, 0).unwrap().text, "👍🏽");
        assert_eq!(grid.cell(0, 0).unwrap().width, CellWidth::Double);
        assert_eq!(grid.cell(0, 1).unwrap().width, CellWidth::Continuation);
        assert_eq!(grid.cursor.column, 2);
    }

    #[test]
    fn flag_and_zwj_family_are_single_grapheme_cells() {
        let mut grid = Grid::new(2, 12, 0).unwrap();
        write_line(&mut grid, "🇮🇹");
        assert_eq!(grid.cell(0, 0).unwrap().text, "🇮🇹");
        assert_eq!(grid.cell(0, 0).unwrap().width, CellWidth::Double);
        write_line(&mut grid, "\n👨‍👩‍👧‍👦");
        assert_eq!(grid.cell(1, 0).unwrap().text, "👨‍👩‍👧‍👦");
        assert_eq!(grid.cell(1, 0).unwrap().width, CellWidth::Double);
        assert_eq!(grid.cell(1, 1).unwrap().width, CellWidth::Continuation);
    }

    #[test]
    fn variation_selector_expands_cell_and_reserves_continuation() {
        let mut grid = Grid::new(1, 6, 0).unwrap();
        write_line(&mut grid, "✈️");
        assert_eq!(grid.cell(0, 0).unwrap().text, "✈️");
        assert_eq!(grid.cell(0, 0).unwrap().width, CellWidth::Double);
        assert_eq!(grid.cell(0, 1).unwrap().width, CellWidth::Continuation);
        assert_eq!(grid.cursor.column, 2);
    }

    #[test]
    fn variation_selector_preserves_original_cell_attributes() {
        let mut grid = Grid::new(1, 6, 0).unwrap();
        grid.attributes.bold = true;
        grid.write_char('✈');
        grid.attributes.bold = false;
        grid.write_char('\u{FE0F}');
        assert!(grid.cell(0, 0).unwrap().attributes.bold);
        assert!(grid.cell(0, 1).unwrap().attributes.bold);
    }

    #[test]
    fn emoji_widening_clears_an_overlapped_wide_grapheme_completely() {
        let mut grid = Grid::new(1, 8, 0).unwrap();
        grid.write_char('✈');
        grid.write_char('界');
        grid.move_cursor(0, 0);
        grid.write_char('✈');
        grid.write_char('\u{FE0F}');
        assert_eq!(grid.cell(0, 0).unwrap().width, CellWidth::Double);
        assert_eq!(grid.cell(0, 1).unwrap().width, CellWidth::Continuation);
        assert_eq!(grid.cell(0, 2).unwrap().text, " ");
        assert_eq!(grid.cell(0, 3).unwrap().text, " ");
    }

    #[test]
    fn emoji_widening_at_right_edge_wraps_the_complete_grapheme() {
        let mut grid = Grid::new(2, 4, 4).unwrap();
        write_line(&mut grid, "abc✈️");
        assert_eq!(grid.cell(0, 3).unwrap().text, " ");
        assert_eq!(grid.cell(1, 0).unwrap().text, "✈️");
        assert_eq!(grid.cell(1, 0).unwrap().width, CellWidth::Double);
        assert_eq!(grid.cell(1, 1).unwrap().width, CellWidth::Continuation);
    }

    #[test]
    fn shrinking_height_moves_removed_top_rows_into_scrollback() {
        let mut grid = Grid::new(4, 8, 8).unwrap();
        write_line(&mut grid, "one\ntwo\nthree\nfour");
        grid.resize(2, 8).unwrap();
        assert_eq!(grid.scrollback.to_text(), "one\ntwo");
        assert_eq!(row_text(&grid, 0), "three");
        assert_eq!(row_text(&grid, 1), "four");
    }

    #[test]
    fn growing_height_preserves_existing_rows_and_adds_blank_rows() {
        let mut grid = Grid::new(2, 8, 8).unwrap();
        write_line(&mut grid, "one\ntwo");
        grid.resize(4, 8).unwrap();
        assert_eq!(row_text(&grid, 0), "one");
        assert_eq!(row_text(&grid, 1), "two");
        assert_eq!(row_text(&grid, 2), "");
        assert_eq!(row_text(&grid, 3), "");
    }

    #[test]
    fn shrinking_width_does_not_leave_half_a_wide_grapheme() {
        let mut grid = Grid::new(1, 4, 0).unwrap();
        grid.write_char('界');
        grid.resize(1, 1).unwrap();
        assert_eq!(grid.cell(0, 0).unwrap().text, " ");
        assert_eq!(grid.cell(0, 0).unwrap().width, CellWidth::Single);
    }

    #[test]
    fn resize_keeps_cursor_on_the_retained_content() {
        let mut grid = Grid::new(4, 8, 8).unwrap();
        write_line(&mut grid, "one\ntwo\nthree\nfour");
        grid.move_cursor(3, 2);
        grid.resize(2, 8).unwrap();
        assert_eq!(grid.cursor.row, 1);
        assert_eq!(grid.cursor.column, 2);
    }

    #[test]
    fn invalid_resize_does_not_mutate_grid_or_scrollback() {
        let mut grid = Grid::new(2, 8, 8).unwrap();
        write_line(&mut grid, "keep");
        let before = grid.cells.clone();
        assert_eq!(grid.resize(0, 8), Err(GridError::EmptyDimensions));
        assert_eq!(grid.resize(usize::MAX, 2), Err(GridError::GridTooLarge));
        assert_eq!(grid.cells, before);
        assert!(grid.scrollback.is_empty());
    }
