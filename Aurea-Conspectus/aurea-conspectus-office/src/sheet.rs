// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

/// Most cells a workbook may hold (4 million); larger files are refused.
pub const MAX_CELLS: usize = 4_000_000;

/// Horizontal alignment of a cell's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CellAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// One cell, already formatted for display.
///
/// Numbers and dates are formatted the way the file asks (decimals, percent,
/// thousands); dates are written as ISO 8601 (`2026-12-30`) because the
/// reading order of a locale belongs to the application, not the file reader.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cell {
    pub text: String,
    pub align: CellAlign,
}

impl Cell {
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
}

/// One sheet: rows of cells, every row as long as the widest one.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<Cell>>,
    /// Column widths in characters, one per column (default 8.43).
    pub column_widths: Vec<f32>,
}

impl Sheet {
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn column_count(&self) -> usize {
        self.rows.first().map_or(0, Vec::len)
    }

    /// Makes every row as long as the longest and gives every column a width.
    pub(crate) fn finish(&mut self) {
        let columns = self.rows.iter().map(Vec::len).max().unwrap_or(0);
        for row in &mut self.rows {
            row.resize(columns, Cell::default());
        }
        self.column_widths.resize(columns, 8.43);
    }
}

/// A set of sheets.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Workbook {
    pub sheets: Vec<Sheet>,
}
