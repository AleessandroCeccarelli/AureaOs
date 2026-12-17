// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tab strip as a themed render plan, drawn by the normal text pipeline.

use aurea_terminal_screen::{CellWidth, UnderlineStyle};

use super::{TAB_STRIP_ROWS, TabLayout};
use crate::{Color, RenderCell, RenderRow, TerminalPalette, TerminalRenderPlan};

fn cell(column: usize, text: &str, foreground: Color, background: Color) -> RenderCell {
    RenderCell {
        column,
        text: text.to_owned(),
        width: CellWidth::Single,
        foreground,
        background,
        bold: false,
        faint: false,
        italic: false,
        underline: UnderlineStyle::None,
        strike: false,
        hidden: false,
    }
}

fn truncate(title: &str, max: usize) -> String {
    let count = title.chars().count();
    if count <= max {
        return title.to_owned();
    }
    let keep = max.saturating_sub(1);
    let mut short: String = title.chars().take(keep).collect();
    short.push('…');
    short
}

/// Build the strip: a padding row on top and one row of tabs under it.
pub fn tab_strip_plan<I>(
    layout: &TabLayout<I>,
    columns: usize,
    palette: TerminalPalette,
) -> TerminalRenderPlan {
    let strip = palette.tab_strip;
    let mut label_row: Vec<RenderCell> = (0..columns)
        .map(|column| cell(column, " ", palette.text_secondary, strip))
        .collect();
    let mut top_row: Vec<RenderCell> = (0..columns)
        .map(|column| cell(column, " ", palette.text_secondary, strip))
        .collect();

    for slot in &layout.slots {
        let (foreground, background) = if slot.active {
            (palette.text_primary, palette.tab_active)
        } else {
            (palette.text_secondary, palette.tab_inactive)
        };
        let end = slot.end.min(columns);
        for column in slot.start..end {
            label_row[column] = cell(column, " ", foreground, background);
            if slot.active {
                top_row[column] = cell(column, " ", foreground, background);
            }
        }
        let title = truncate(&slot.title, slot.end - slot.start - 4);
        for (offset, ch) in title.chars().enumerate() {
            let column = slot.start + 1 + offset;
            if column < end {
                label_row[column] = cell(column, &ch.to_string(), foreground, background);
            }
        }
        let close = slot.close_column();
        if close < columns {
            label_row[close] = cell(close, "×", palette.text_secondary, background);
        }
    }
    let plus = layout.new_tab_start + 1;
    if plus < columns {
        label_row[plus] = cell(plus, "+", palette.text_primary, strip);
    }

    let rows = [top_row, label_row]
        .into_iter()
        .enumerate()
        .map(|(index, cells)| RenderRow {
            absolute_row: index,
            is_history: false,
            cells,
        })
        .collect::<Vec<_>>();
    debug_assert_eq!(rows.len(), usize::from(TAB_STRIP_ROWS));
    TerminalRenderPlan {
        columns,
        first_row: 0,
        rows,
        cursor: None,
        background: strip,
        foreground: palette.text_primary,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/chrome_tab_plan_tests.rs"]
mod tests;
