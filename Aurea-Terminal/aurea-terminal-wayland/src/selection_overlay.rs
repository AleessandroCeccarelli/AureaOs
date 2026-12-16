// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal selection overlay
// Copyright (C) 2026 Alessandro Ceccarelli

//! Paints the active selection onto a render plan using theme colors.

use aurea_terminal_screen::{CellWidth, SelectionPoint, TerminalSelection};

use crate::{Color, TerminalRenderPlan};

/// Recolor the selected cells of `plan`. Coordinates are combined-history rows,
/// inclusive at both ends, matching `TerminalSelection::selected_history_text`.
pub fn apply_selection(
    plan: &mut TerminalRenderPlan,
    selection: TerminalSelection,
    background: Color,
    foreground: Color,
) {
    if selection.is_empty() {
        return;
    }
    let (mut start, mut end) = ordered(selection);
    let columns = plan.columns.max(1);
    start.column = start.column.min(columns - 1);
    end.column = end.column.min(columns - 1);

    for row in &mut plan.rows {
        if row.absolute_row < start.row || row.absolute_row > end.row {
            continue;
        }
        let first = if row.absolute_row == start.row {
            start.column
        } else {
            0
        };
        let last = if row.absolute_row == end.row {
            end.column
        } else {
            columns - 1
        };
        let mut covered_wide = false;
        for cell in &mut row.cells {
            // A selected wide grapheme also owns its continuation cell.
            let in_range = (first..=last).contains(&cell.column)
                || (cell.width == CellWidth::Continuation && covered_wide);
            covered_wide = in_range && cell.width == CellWidth::Double;
            if in_range {
                cell.background = background;
                cell.foreground = foreground;
            }
        }
    }
}

fn ordered(selection: TerminalSelection) -> (SelectionPoint, SelectionPoint) {
    let (a, b) = (selection.anchor(), selection.extent());
    if a <= b { (a, b) } else { (b, a) }
}

#[cfg(test)]
#[path = "../tests/unit/selection_overlay_tests.rs"]
mod tests;
