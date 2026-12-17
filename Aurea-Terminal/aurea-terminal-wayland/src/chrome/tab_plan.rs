// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tab titles as themed render cells; icons and close buttons are painted on top.

use aurea_terminal_screen::{CellWidth, UnderlineStyle};

use super::TabLayout;
use crate::{Color, RenderCell, TerminalPalette};

pub(super) fn plain_cell(
    column: usize,
    text: &str,
    foreground: Color,
    background: Color,
) -> RenderCell {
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

pub(super) fn tab_row<I>(
    layout: &TabLayout<I>,
    columns: usize,
    palette: TerminalPalette,
) -> Vec<RenderCell> {
    let strip = palette.tab_strip;
    let mut cells: Vec<RenderCell> = (0..columns)
        .map(|column| plain_cell(column, " ", palette.text_secondary, strip))
        .collect();
    for slot in &layout.slots {
        let (foreground, background) = if slot.active {
            (palette.text_primary, palette.tab_active)
        } else {
            (palette.text_secondary, strip)
        };
        let end = slot.end.min(columns);
        for (column, cell) in cells.iter_mut().enumerate().take(end).skip(slot.start) {
            *cell = plain_cell(column, " ", foreground, background);
        }
        let title = truncate(&slot.title, slot.end - slot.start - 7);
        for (offset, ch) in title.chars().enumerate() {
            let column = slot.start + 4 + offset;
            if column < end {
                cells[column] = plain_cell(column, &ch.to_string(), foreground, background);
            }
        }
    }
    cells
}

#[cfg(test)]
#[path = "../../tests/unit/chrome_tab_plan_tests.rs"]
mod tests;
