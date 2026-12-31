// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use super::number_format::{NumberFormat, format_number};
use super::reference::{MAX_COLUMNS, MAX_ROWS, parse};
use super::styles::CellStyles;
use crate::OfficeError;
use crate::sheet::{Cell, CellAlign, Sheet};
use crate::xml::{Token, XmlReader};

/// One cell while it is being read.
#[derive(Default)]
struct Pending {
    kind: String,
    style: Option<usize>,
    value: String,
    inline: String,
}

pub(super) fn read(
    part: &[u8],
    strings: &[String],
    styles: &CellStyles,
    date1904: bool,
    cells_left: &mut usize,
) -> Result<Sheet, OfficeError> {
    let mut reader = XmlReader::new(part)?;
    let mut sheet = Sheet::default();
    let mut row = 0usize;
    let mut next_column = 0usize;
    let mut position = (0usize, 0usize);
    let mut cell: Option<Pending> = None;
    let mut in_value = false;
    let mut in_inline_text = false;
    let mut in_formula = false;
    let mut in_inline = false;
    let mut seen_rows = 0usize;
    let mut allocated = *cells_left;
    while let Some(token) = reader.next_token()? {
        match &token {
            Token::Start { name, .. } => match name.as_str() {
                "col" => read_columns(&token, &mut sheet),
                "row" => {
                    row = match token.attr("r").and_then(|r| r.parse::<usize>().ok()) {
                        Some(r) if (1..=MAX_ROWS).contains(&r) => r - 1,
                        _ if seen_rows == 0 => 0,
                        _ => row + 1,
                    };
                    seen_rows += 1;
                    next_column = 0;
                }
                "c" => {
                    position = match token.attr("r").and_then(parse) {
                        Some(found) => found,
                        None => (row, next_column),
                    };
                    next_column = position.1 + 1;
                    cell = Some(Pending {
                        kind: token.attr("t").unwrap_or("n").to_owned(),
                        style: token.attr("s").and_then(|s| s.parse().ok()),
                        ..Pending::default()
                    });
                }
                "v" if cell.is_some() => in_value = true,
                "f" => in_formula = true,
                "is" => in_inline = true,
                "t" if in_inline => in_inline_text = true,
                _ => {}
            },
            Token::End { name } => match name.as_str() {
                "v" => in_value = false,
                "f" => in_formula = false,
                "is" => in_inline = false,
                "t" => in_inline_text = false,
                "c" => {
                    if let Some(pending) = cell.take() {
                        let (text, align) = resolve(&pending, strings, styles, date1904);
                        if !text.is_empty() {
                            place(&mut sheet, position, Cell { text, align }, &mut allocated)?;
                        }
                    }
                }
                _ => {}
            },
            Token::Text(text) => {
                if let Some(pending) = cell.as_mut() {
                    if in_value && !in_formula {
                        pending.value.push_str(text);
                    } else if in_inline_text {
                        pending.inline.push_str(text);
                    }
                }
            }
        }
    }
    let columns = sheet.rows.iter().map(Vec::len).max().unwrap_or(0);
    if sheet.rows.len().saturating_mul(columns) > *cells_left {
        return Err(OfficeError::TooLarge);
    }
    *cells_left -= sheet.rows.len() * columns;
    sheet.finish();
    Ok(sheet)
}

fn read_columns(token: &Token, sheet: &mut Sheet) {
    let parse = |key: &str| token.attr(key).and_then(|v| v.parse::<usize>().ok());
    let (Some(min), Some(max)) = (parse("min"), parse("max")) else {
        return;
    };
    let width = token
        .attr("width")
        .and_then(|w| w.parse::<f32>().ok())
        .filter(|w| w.is_finite() && *w > 0.0 && *w < 255.0);
    let Some(width) = width else {
        return;
    };
    if min == 0 || max < min || max > MAX_COLUMNS {
        return;
    }
    if sheet.column_widths.len() < max {
        sheet.column_widths.resize(max, 8.43);
    }
    for column in min..=max {
        sheet.column_widths[column - 1] = width;
    }
}

fn resolve(
    pending: &Pending,
    strings: &[String],
    styles: &CellStyles,
    date1904: bool,
) -> (String, CellAlign) {
    match pending.kind.as_str() {
        "s" => {
            let text = pending
                .value
                .trim()
                .parse::<usize>()
                .ok()
                .and_then(|index| strings.get(index))
                .cloned()
                .unwrap_or_default();
            (text, CellAlign::Left)
        }
        "str" => (pending.value.clone(), CellAlign::Left),
        "inlineStr" => (pending.inline.clone(), CellAlign::Left),
        "b" => (
            if pending.value.trim() == "1" {
                "TRUE"
            } else {
                "FALSE"
            }
            .to_owned(),
            CellAlign::Center,
        ),
        "e" => (pending.value.clone(), CellAlign::Center),
        "d" => (pending.value.clone(), CellAlign::Right),
        _ => number(pending, styles, date1904),
    }
}

fn number(pending: &Pending, styles: &CellStyles, date1904: bool) -> (String, CellAlign) {
    let raw = pending.value.trim();
    if raw.is_empty() {
        return (String::new(), CellAlign::Left);
    }
    let format = styles.format(pending.style);
    match raw.parse::<f64>() {
        Ok(_) if format == NumberFormat::Text => (raw.to_owned(), CellAlign::Left),
        Ok(value) => (format_number(value, format, date1904), CellAlign::Right),
        Err(_) => (raw.to_owned(), CellAlign::Left),
    }
}

fn place(
    sheet: &mut Sheet,
    (row, column): (usize, usize),
    cell: Cell,
    budget: &mut usize,
) -> Result<(), OfficeError> {
    if row >= MAX_ROWS || column >= MAX_COLUMNS {
        return Ok(());
    }
    if sheet.rows.len() <= row {
        sheet.rows.resize_with(row + 1, Vec::new);
    }
    let cells = &mut sheet.rows[row];
    if cells.len() <= column {
        let growth = column + 1 - cells.len();
        if growth > *budget {
            return Err(OfficeError::TooLarge);
        }
        *budget -= growth;
        cells.resize(column + 1, Cell::default());
    }
    cells[column] = cell;
    Ok(())
}
