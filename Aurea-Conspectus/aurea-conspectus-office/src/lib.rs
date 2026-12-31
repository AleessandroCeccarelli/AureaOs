// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only readers for the office files Conspectus can preview: CSV and
//! Excel (`.xlsx`) spreadsheets and Word (`.docx`) documents.
//!
//! The readers turn a file into a plain document model (text, tables, styles
//! that matter for reading). They do not lay pages out and they never run
//! anything from the file: macros, links and external data are ignored.
//! What cannot be shown is kept as a labelled placeholder, never dropped.

mod csv;
mod docx;
mod error;
mod kind;
mod package;
mod sheet;
mod word;
mod xlsx;
mod xml;

pub use csv::read_csv;
pub use docx::read_docx;
pub use error::OfficeError;
pub use kind::{OfficeKind, detect_office};
pub use package::{MAX_PACKAGE_BYTES, MAX_PART_BYTES};
pub use sheet::{Cell, CellAlign, MAX_CELLS, Sheet, Workbook};
pub use word::{
    Align, Block, Inline, PageSetup, Paragraph, ParagraphKind, Placeholder, Run, Table,
    WordDocument,
};
pub use xlsx::read_xlsx;
