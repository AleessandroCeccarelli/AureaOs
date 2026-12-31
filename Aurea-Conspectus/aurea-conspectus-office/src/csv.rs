// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::OfficeError;
use crate::sheet::{Cell, CellAlign, MAX_CELLS, Sheet};

/// Largest CSV file read (64 MiB).
const MAX_CSV_BYTES: usize = 64 * 1024 * 1024;
const DELIMITERS: [char; 4] = [',', ';', '\t', '|'];

/// Reads a delimited text file. The delimiter (comma, semicolon, tab or bar)
/// is guessed from the first lines. Text is UTF-8, or Latin-1 when it is not.
/// Quoted fields may contain delimiters, doubled quotes and line breaks.
pub fn read_csv(bytes: &[u8], name: &str) -> Result<Sheet, OfficeError> {
    if bytes.len() > MAX_CSV_BYTES {
        return Err(OfficeError::TooLarge);
    }
    if bytes.contains(&0) {
        return Err(OfficeError::NotThisFormat);
    }
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let text: String = match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().map(|byte| char::from(*byte)).collect(),
    };
    let delimiter = guess_delimiter(&text);
    let mut sheet = Sheet {
        name: name.to_owned(),
        ..Sheet::default()
    };
    let mut cells = 0usize;
    for record in records(&text, delimiter) {
        cells += record.len();
        if cells > MAX_CELLS {
            return Err(OfficeError::TooLarge);
        }
        sheet.rows.push(
            record
                .into_iter()
                .map(|text| {
                    let align = if looks_numeric(&text) {
                        CellAlign::Right
                    } else {
                        CellAlign::Left
                    };
                    Cell { text, align }
                })
                .collect(),
        );
    }
    sheet.finish();
    Ok(sheet)
}

fn looks_numeric(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty() && text.parse::<f64>().is_ok_and(f64::is_finite)
}

/// The delimiter that appears most in the first ten lines, outside quotes.
fn guess_delimiter(text: &str) -> char {
    let mut counts = [0usize; 4];
    let mut in_quotes = false;
    let mut lines = 0;
    for ch in text.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            '\n' if !in_quotes => {
                lines += 1;
                if lines == 10 {
                    break;
                }
            }
            other if !in_quotes => {
                if let Some(index) = DELIMITERS.iter().position(|d| *d == other) {
                    counts[index] += 1;
                }
            }
            _ => {}
        }
    }
    let (best, count) = counts
        .iter()
        .enumerate()
        .max_by_key(|(index, count)| (**count, usize::MAX - index))
        .map(|(index, count)| (index, *count))
        .unwrap_or((0, 0));
    if count == 0 { ',' } else { DELIMITERS[best] }
}

fn records(text: &str, delimiter: char) -> Vec<Vec<String>> {
    let mut records = Vec::new();
    let mut record: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut field_started = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
            continue;
        }
        match ch {
            '"' if field.is_empty() => {
                in_quotes = true;
                field_started = true;
            }
            c if c == delimiter => {
                record.push(std::mem::take(&mut field));
                field_started = true;
            }
            '\r' | '\n' => {
                if ch == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                if field_started || !field.is_empty() || !record.is_empty() {
                    record.push(std::mem::take(&mut field));
                    records.push(std::mem::take(&mut record));
                } else {
                    // A blank line is kept as an empty row.
                    records.push(Vec::new());
                }
                field_started = false;
            }
            other => {
                field.push(other);
                field_started = true;
            }
        }
    }
    if field_started || !field.is_empty() || !record.is_empty() {
        record.push(field);
        records.push(record);
    }
    records
}
