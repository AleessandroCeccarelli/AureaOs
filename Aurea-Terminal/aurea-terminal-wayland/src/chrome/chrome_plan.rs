// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Menu row and tab row combined into one render plan.

use super::menu_plan::menu_row;
use super::tab_plan::tab_row;
use super::{MenuLayout, TabLayout};
use crate::{RenderRow, TerminalPalette, TerminalRenderPlan};

pub fn chrome_plan<I>(
    menu: &MenuLayout,
    tabs: &TabLayout<I>,
    columns: usize,
    palette: TerminalPalette,
) -> TerminalRenderPlan {
    let rows = [
        menu_row(menu, columns, palette),
        tab_row(tabs, columns, palette),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, cells)| RenderRow {
        absolute_row: index,
        is_history: false,
        cells,
    })
    .collect();
    TerminalRenderPlan {
        columns,
        first_row: 0,
        rows,
        cursor: None,
        background: palette.tab_strip,
        foreground: palette.text_primary,
    }
}
