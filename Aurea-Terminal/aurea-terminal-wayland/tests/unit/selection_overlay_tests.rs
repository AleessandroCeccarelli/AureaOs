use aurea_terminal_screen::{SelectionPoint, TerminalSelection};

use super::apply_selection;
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

fn selected(plan: &TerminalRenderPlan, bg: Color) -> Vec<(usize, usize)> {
    plan.rows
        .iter()
        .flat_map(|row| {
            row.cells
                .iter()
                .filter(|cell| cell.background == bg)
                .map(|cell| (row.absolute_row, cell.column))
        })
        .collect()
}

#[test]
fn highlights_linear_range_across_rows() {
    let mut plan = plan(3, 4);
    let bg = Color::rgb(9, 9, 9);
    let selection = TerminalSelection::new(SelectionPoint::new(10, 2), SelectionPoint::new(11, 1));
    apply_selection(&mut plan, selection, bg, Color::rgb(255, 255, 255));
    assert_eq!(
        selected(&plan, bg),
        vec![(10, 2), (10, 3), (11, 0), (11, 1)]
    );
}

#[test]
fn reversed_selection_highlights_same_cells() {
    let mut plan = plan(2, 3);
    let bg = Color::rgb(9, 9, 9);
    let selection = TerminalSelection::new(SelectionPoint::new(11, 1), SelectionPoint::new(10, 1));
    apply_selection(&mut plan, selection, bg, Color::rgb(255, 255, 255));
    assert_eq!(selected(&plan, bg).len(), 4);
}

#[test]
fn empty_selection_changes_nothing() {
    let mut plan = plan(1, 3);
    let original = plan.clone();
    let point = SelectionPoint::new(10, 1);
    apply_selection(
        &mut plan,
        TerminalSelection::collapsed(point),
        Color::rgb(9, 9, 9),
        Color::rgb(255, 255, 255),
    );
    assert_eq!(plan, original);
}
