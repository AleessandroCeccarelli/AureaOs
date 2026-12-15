// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-wayland/src/text_layout.rs.
use super::*;

    fn style() -> TextRunStyle {
        TextRunStyle {
            foreground: Color::rgb(240, 240, 240),
            bold: false,
            italic: false,
            faint: false,
        }
    }

    #[test]
    fn row_builder_groups_styles_and_preserves_wide_cell_spans() {
        use crate::{RenderCell, RenderRow};
        use aurea_terminal_screen::{CellWidth, UnderlineStyle};

        let base = Color::rgb(240, 240, 240);
        let accent = Color::rgb(90, 160, 240);
        let row = RenderRow {
            absolute_row: 7,
            is_history: false,
            cells: vec![
                RenderCell {
                    column: 0,
                    text: "A".into(),
                    width: CellWidth::Single,
                    foreground: base,
                    background: Color::rgb(0, 0, 0),
                    bold: false,
                    faint: false,
                    italic: false,
                    underline: UnderlineStyle::None,
                    strike: false,
                    hidden: false,
                },
                RenderCell {
                    column: 1,
                    text: "B".into(),
                    width: CellWidth::Single,
                    foreground: accent,
                    background: Color::rgb(0, 0, 0),
                    bold: false,
                    faint: false,
                    italic: false,
                    underline: UnderlineStyle::None,
                    strike: false,
                    hidden: false,
                },
                RenderCell {
                    column: 2,
                    text: "界".into(),
                    width: CellWidth::Double,
                    foreground: accent,
                    background: Color::rgb(0, 0, 0),
                    bold: false,
                    faint: false,
                    italic: false,
                    underline: UnderlineStyle::None,
                    strike: false,
                    hidden: false,
                },
                RenderCell {
                    column: 3,
                    text: "".into(),
                    width: CellWidth::Continuation,
                    foreground: accent,
                    background: Color::rgb(0, 0, 0),
                    bold: false,
                    faint: false,
                    italic: false,
                    underline: UnderlineStyle::None,
                    strike: false,
                    hidden: false,
                },
            ],
        };

        let runs = build_text_runs(&row, TextDirection::Auto);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].start_column, 0);
        assert_eq!(runs[0].cells.len(), 1);
        assert_eq!(runs[1].start_column, 1);
        assert_eq!(runs[1].cells.len(), 2);
        assert_eq!(runs[1].cells[1].column_span, 2);
        assert_eq!(runs[1].validate(), Ok(()));
    }

    #[test]
    fn accepts_contiguous_single_and_double_width_cells() {
        let run = TextRun {
            row: 3,
            start_column: 2,
            direction: TextDirection::Auto,
            style: style(),
            cells: vec![
                TextRunCell {
                    column: 2,
                    column_span: 1,
                    text: "A",
                },
                TextRunCell {
                    column: 3,
                    column_span: 2,
                    text: "界",
                },
                TextRunCell {
                    column: 5,
                    column_span: 1,
                    text: "B",
                },
            ],
        };
        assert_eq!(run.validate(), Ok(()));
        assert_eq!(run.end_column(), Some(6));
        assert_eq!(run.byte_len(), 5);
    }

    #[test]
    fn rejects_gaps_overlaps_and_invalid_spans() {
        for cells in [
            vec![
                TextRunCell {
                    column: 1,
                    column_span: 1,
                    text: "A",
                },
                TextRunCell {
                    column: 3,
                    column_span: 1,
                    text: "B",
                },
            ],
            vec![
                TextRunCell {
                    column: 1,
                    column_span: 2,
                    text: "界",
                },
                TextRunCell {
                    column: 2,
                    column_span: 1,
                    text: "B",
                },
            ],
            vec![TextRunCell {
                column: 1,
                column_span: 0,
                text: "A",
            }],
        ] {
            let run = TextRun {
                row: 0,
                start_column: 1,
                direction: TextDirection::Auto,
                style: style(),
                cells,
            };
            assert_eq!(run.validate(), Err(TextRunError::InvalidCellMapping));
        }
    }

    #[test]
    fn rejects_empty_text_and_unbounded_runs() {
        let empty = TextRun {
            row: 0,
            start_column: 0,
            direction: TextDirection::Auto,
            style: style(),
            cells: vec![TextRunCell {
                column: 0,
                column_span: 1,
                text: "",
            }],
        };
        assert_eq!(empty.validate(), Err(TextRunError::InvalidCellMapping));

        let oversized_text = "x".repeat(MAX_TEXT_RUN_BYTES + 1);
        let oversized = TextRun {
            row: 0,
            start_column: 0,
            direction: TextDirection::Auto,
            style: style(),
            cells: vec![TextRunCell {
                column: 0,
                column_span: 1,
                text: &oversized_text,
            }],
        };
        assert_eq!(oversized.validate(), Err(TextRunError::TextTooLarge));
    }
