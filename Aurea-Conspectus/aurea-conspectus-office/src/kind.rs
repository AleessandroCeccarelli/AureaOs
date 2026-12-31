// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::OfficeError;
use crate::package::Package;

/// The office families Conspectus can preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfficeKind {
    /// Word (`.docx`).
    Word,
    /// Excel (`.xlsx`).
    Spreadsheet,
    /// PowerPoint (`.pptx`); recognised, not readable yet.
    Presentation,
}

/// Looks inside a ZIP package to see which office format it is.
///
/// `Ok(None)` means a valid ZIP that is not an office file. A password-protected
/// Office file is reported as [`OfficeError::Encrypted`] so the application can
/// say so.
pub fn detect_office(bytes: &[u8]) -> Result<Option<OfficeKind>, OfficeError> {
    let package = match Package::open(bytes) {
        Ok(package) => package,
        Err(OfficeError::NotThisFormat) => return Ok(None),
        Err(error) => return Err(error),
    };
    Ok(if package.has_part("word/document.xml") {
        Some(OfficeKind::Word)
    } else if package.has_part("xl/workbook.xml") {
        Some(OfficeKind::Spreadsheet)
    } else if package.has_part("ppt/presentation.xml") {
        Some(OfficeKind::Presentation)
    } else {
        None
    })
}
