// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Menu row (File Edit View Tabs Help and the new tab button) as render cells.

use super::menu_layout::{MenuLayout, group_label};
use super::tab_plan::plain_cell;
use crate::{RenderCell, TerminalPalette};

pub(super) fn menu_row(
    layout: &MenuLayout,
    columns: usize,
    palette: TerminalPalette,
) -> Vec<RenderCell> {
    let background = palette.toolbar;
    let mut cells: Vec<RenderCell> = (0..columns)
        .map(|column| plain_cell(column, " ", palette.text_primary, background))
        .collect();
    for &(group, start, _) in &layout.items {
        for (offset, ch) in group_label(group).chars().enumerate() {
            let column = start + 1 + offset;
            if column < columns {
                cells[column] =
                    plain_cell(column, &ch.to_string(), palette.text_primary, background);
            }
        }
    }
    let plus = layout.new_tab_start + 1;
    if plus < columns {
        cells[plus] = plain_cell(plus, "+", palette.text_primary, background);
    }
    cells
}

#[cfg(test)]
#[path = "../../tests/unit/chrome_menu_plan_tests.rs"]
mod tests;
