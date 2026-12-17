use aurea_terminal_screen::{SearchMatch, SearchPoint};

use super::apply_matches;
use crate::{Color, RenderCell, RenderRow, TerminalRenderPlan};

fn plan(rows: usize, columns: usize) -> TerminalRenderPlan {
    let base = Color::rgb(1, 2, 3);
    let rows = (0..rows)
        .map(|row| RenderRow {
            absolute_row: 10 + row,
            is_history: false,
            cells: (0..columns)
                .map(|column| RenderCell {
                    column,
                    text: "x".into(),
                    width: aurea_terminal_screen::CellWidth::Single,
                    foreground: base,
                    background: base,
                    bold: false,
                    faint: false,
                    italic: false,
                    underline: aurea_terminal_screen::UnderlineStyle::None,
                    strike: false,
                    hidden: false,
                })
                .collect(),
        })
        .collect();
    TerminalRenderPlan {
        columns,
        first_row: 10,
        rows,
        cursor: None,
        background: base,
        foreground: base,
    }
}

fn found(row: usize, from: usize, to: usize) -> SearchMatch {
    SearchMatch {
        start: SearchPoint { row, column: from },
        end: SearchPoint { row, column: to },
    }
}

#[test]
fn current_match_is_strong_and_others_soft() {
    let mut plan = plan(2, 6);
    let (soft, strong, text) = (
        Color::rgb(1, 1, 9),
        Color::rgb(2, 2, 9),
        Color::rgb(255, 255, 255),
    );
    let matches = [found(10, 0, 1), found(11, 3, 4)];
    apply_matches(&mut plan, &matches, Some(1), (soft, strong, text));
    assert_eq!(plan.rows[0].cells[0].background, soft);
    assert_eq!(plan.rows[0].cells[2].background, Color::rgb(1, 2, 3));
    assert_eq!(plan.rows[1].cells[3].background, strong);
    assert_eq!(plan.rows[1].cells[3].foreground, text);
}
