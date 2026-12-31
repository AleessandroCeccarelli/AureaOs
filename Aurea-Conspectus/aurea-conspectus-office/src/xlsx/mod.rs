// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

//! Excel (`.xlsx`) reader.

mod date;
mod number_format;
mod reference;
mod shared_strings;
mod sheet_xml;
mod styles;
mod workbook;

use crate::OfficeError;
use crate::package::Package;
use crate::sheet::Workbook;

/// Reads the visible sheets of an Excel workbook.
///
/// Formulas show the result Excel stored; nothing is recalculated. Merged
/// cells, charts, pictures and conditional formatting are not shown.
pub fn read_xlsx(bytes: &[u8]) -> Result<Workbook, OfficeError> {
    let mut package = Package::open(bytes)?;
    let info = workbook::read(&mut package)?;
    let strings = match package.read_part("xl/sharedStrings.xml")? {
        Some(part) => shared_strings::read(&part)?,
        None => Vec::new(),
    };
    let styles = match package.read_part("xl/styles.xml")? {
        Some(part) => styles::read(&part)?,
        None => styles::CellStyles::default(),
    };
    let mut book = Workbook::default();
    let mut cells_left = crate::sheet::MAX_CELLS;
    for entry in info.sheets {
        let part = package
            .read_part(&entry.part)?
            .ok_or(OfficeError::Corrupt)?;
        let mut sheet = sheet_xml::read(&part, &strings, &styles, info.date1904, &mut cells_left)?;
        sheet.name = entry.name;
        book.sheets.push(sheet);
    }
    if book.sheets.is_empty() {
        return Err(OfficeError::Corrupt);
    }
    Ok(book)
}
