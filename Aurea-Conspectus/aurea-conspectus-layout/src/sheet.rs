// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_office::{CellAlign, Sheet, Workbook};

use crate::Layout;
use crate::canvas::{BLACK, Canvas, Rgb};
use crate::font::{FontSet, Slot};

const MARGIN: f32 = 36.0;
const PORTRAIT: (f32, f32) = (595.0, 842.0);
const LANDSCAPE: (f32, f32) = (842.0, 595.0);
const SIZE: f32 = 9.0;
const PADDING: f32 = 3.0;
const ROW_HEIGHT: f32 = 16.0;
const TITLE_HEIGHT: f32 = 24.0;
const GRID: Rgb = (0.75, 0.75, 0.75);
/// Width of one "character" of an Excel column, in points.
const CHARACTER: f32 = 5.25;

/// Prints every sheet of a workbook, one after the other.
///
/// A sheet wider than a portrait page goes on landscape pages; if it is still
/// too wide its columns continue on further pages after the rows of the first
/// ones (the order printers use). Text that does not fit its cell is cut at
/// the cell edge, and only the first line of a cell is shown.
pub fn layout_workbook(workbook: &Workbook, fonts: &FontSet, title: Option<&str>) -> Layout {
    let mut canvas = Canvas::new(fonts);
    if let Some(title) = title {
        canvas.set_title(title);
    }
    for sheet in &workbook.sheets {
        if canvas.is_full() {
            break;
        }
        draw_sheet(&mut canvas, sheet);
    }
    if canvas.page_count() == 0 {
        canvas.new_page(PORTRAIT.0, PORTRAIT.1);
    }
    canvas.finish()
}

fn column_points(sheet: &Sheet, column: usize) -> f32 {
    let chars = sheet.column_widths.get(column).copied().unwrap_or(8.43);
    chars * CHARACTER + 2.0 * PADDING
}

fn draw_sheet(canvas: &mut Canvas<'_>, sheet: &Sheet) {
    let columns = sheet.column_count();
    let widths: Vec<f32> = (0..columns).map(|c| column_points(sheet, c)).collect();
    let total: f32 = widths.iter().sum();
    let (page_width, page_height) = if total <= PORTRAIT.0 - 2.0 * MARGIN {
        PORTRAIT
    } else {
        LANDSCAPE
    };
    let available = page_width - 2.0 * MARGIN;

    // Split the columns into bands that each fit one page width.
    let mut bands: Vec<(usize, usize)> = Vec::new();
    let mut start = 0;
    let mut used = 0.0;
    for (column, width) in widths.iter().enumerate() {
        if used + width > available && column > start {
            bands.push((start, column));
            start = column;
            used = 0.0;
        }
        used += width;
    }
    bands.push((start, columns));

    let rows_per_page =
        (((page_height - 2.0 * MARGIN - TITLE_HEIGHT) / ROW_HEIGHT).floor() as usize).max(1);
    let row_count = sheet.row_count().max(1);
    for (from, to) in bands {
        let mut row = 0;
        loop {
            if !canvas.new_page(page_width, page_height) {
                return;
            }
            canvas.text(Slot::Bold, 11.0, MARGIN, MARGIN + 11.0, &sheet.name, BLACK);
            let last = (row + rows_per_page).min(sheet.row_count());
            let top = MARGIN + TITLE_HEIGHT;
            draw_grid(canvas, sheet, &widths[from..to], from, row..last, top);
            row = last;
            if row >= row_count || row >= sheet.row_count() {
                break;
            }
        }
    }
}

fn draw_grid(
    canvas: &mut Canvas<'_>,
    sheet: &Sheet,
    widths: &[f32],
    first_column: usize,
    rows: std::ops::Range<usize>,
    top: f32,
) {
    let width: f32 = widths.iter().sum();
    let height = rows.len().max(1) as f32 * ROW_HEIGHT;
    for (index, row) in rows.clone().enumerate() {
        let y = top + index as f32 * ROW_HEIGHT;
        let mut x = MARGIN;
        for (offset, column_width) in widths.iter().enumerate() {
            let cell = &sheet.rows[row][first_column + offset];
            if !cell.text.is_empty() {
                let text = cell.text.lines().next().unwrap_or("");
                canvas.clip(x, y, *column_width, ROW_HEIGHT);
                let text_x = match cell.align {
                    CellAlign::Left => x + PADDING,
                    CellAlign::Center | CellAlign::Right => {
                        let used = canvas.text_width(Slot::Regular, SIZE, text);
                        if cell.align == CellAlign::Right {
                            (x + column_width - PADDING - used).max(x + PADDING)
                        } else {
                            (x + (column_width - used) / 2.0).max(x + PADDING)
                        }
                    }
                };
                canvas.text(
                    Slot::Regular,
                    SIZE,
                    text_x,
                    y + ROW_HEIGHT - 5.0,
                    text,
                    BLACK,
                );
                canvas.restore();
            }
            x += column_width;
        }
    }
    // Grid lines.
    for index in 0..=rows.len() {
        let y = top + index as f32 * ROW_HEIGHT;
        canvas.line(MARGIN, y, MARGIN + width, y, 0.4, GRID);
    }
    let mut x = MARGIN;
    canvas.line(x, top, x, top + height, 0.4, GRID);
    for column_width in widths {
        x += column_width;
        canvas.line(x, top, x, top + height, 0.4, GRID);
    }
}
