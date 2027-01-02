// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

//! Lays documents out into pages and writes them as PDF.
//!
//! Word documents, spreadsheets and plain text become PDF pages with
//! embedded fonts, so one renderer shows them, one print path prints them and
//! "Save as PDF" is free. The fonts come from the caller; every user-facing
//! word ("image", "chart") comes from the caller too.

mod canvas;
mod font;
mod image;
mod labels;
mod plain;
mod sheet;
mod word;
mod wrap;

pub use font::{FontSet, Slot};
pub use image::layout_image;
pub use labels::Labels;
pub use plain::layout_text;
pub use sheet::layout_workbook;
pub use word::layout_word;

/// Most pages one conversion produces; the rest is cut off and reported.
pub const MAX_PAGES: usize = 5000;

/// A finished PDF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub pdf: Vec<u8>,
    pub page_count: usize,
    /// True when the document had more than [`MAX_PAGES`] pages.
    pub truncated: bool,
}
