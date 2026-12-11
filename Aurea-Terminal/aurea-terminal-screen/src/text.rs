// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Plain-text conversion shared by screen and scrollback export.

use crate::{Cell, CellWidth};

/// Convert one terminal row to text, skipping wide-cell continuation slots.
pub(crate) fn cells_to_text(cells: &[Cell]) -> String {
    let mut line = String::new();
    for cell in cells {
        if cell.width != CellWidth::Continuation {
            line.push_str(&cell.text);
        }
    }
    line.trim_end_matches(' ').to_owned()
}
