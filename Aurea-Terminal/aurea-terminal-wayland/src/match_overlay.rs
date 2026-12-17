// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal
// Copyright (C) 2026 Alessandro Ceccarelli

//! Paints search matches onto a render plan: all matches softly, the current one strongly.

use aurea_terminal_screen::SearchMatch;

use crate::{Color, TerminalRenderPlan};

/// Recolor cells covered by `matches`; `current` indexes the focused match.
pub fn apply_matches(
    plan: &mut TerminalRenderPlan,
    matches: &[SearchMatch],
    current: Option<usize>,
    (soft, strong, text): (Color, Color, Color),
) {
    let columns = plan.columns.max(1);
    for (index, found) in matches.iter().enumerate() {
        let background = if current == Some(index) { strong } else { soft };
        for row in &mut plan.rows {
            if row.absolute_row < found.start.row || row.absolute_row > found.end.row {
                continue;
            }
            let first = if row.absolute_row == found.start.row {
                found.start.column
            } else {
                0
            };
            let last = if row.absolute_row == found.end.row {
                found.end.column
            } else {
                columns - 1
            };
            for cell in &mut row.cells {
                if (first..=last).contains(&cell.column) {
                    cell.background = background;
                    if current == Some(index) {
                        cell.foreground = text;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/match_overlay_tests.rs"]
mod tests;
