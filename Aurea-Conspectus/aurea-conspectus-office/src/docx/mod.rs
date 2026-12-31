// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

//! Word (`.docx`) reader.

mod body;
mod numbering;
mod styles;

use crate::OfficeError;
use crate::package::Package;
use crate::word::WordDocument;

/// Reads the body of a Word document: paragraphs, headings, lists, tables,
/// bold/italic/underline/strike, page breaks and page size.
///
/// Pictures, charts and drawings become labelled placeholders. Headers,
/// footers, footnotes, comments and text boxes are not read.
pub fn read_docx(bytes: &[u8]) -> Result<WordDocument, OfficeError> {
    let mut package = Package::open(bytes)?;
    let document = package.require_part("word/document.xml")?;
    let styles = match package.read_part("word/styles.xml")? {
        Some(part) => styles::read(&part)?,
        None => styles::ParagraphStyles::default(),
    };
    let numbering = match package.read_part("word/numbering.xml")? {
        Some(part) => numbering::read(&part)?,
        None => numbering::Numbering::default(),
    };
    body::read(&document, &styles, &numbering)
}
