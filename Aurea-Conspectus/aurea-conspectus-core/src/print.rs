// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::fmt;

use crate::{PageRange, PageRangeError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Portrait,
    Landscape,
}

/// Paper sizes in millimetres (portrait).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaperSize {
    A4,
    A3,
    A5,
    Letter,
    Legal,
}

impl PaperSize {
    pub const fn millimetres(self) -> (u32, u32) {
        match self {
            Self::A4 => (210, 297),
            Self::A3 => (297, 420),
            Self::A5 => (148, 210),
            Self::Letter => (216, 279),
            Self::Legal => (216, 356),
        }
    }
}

/// How the content is scaled onto the paper.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PrintScale {
    /// Shrink or grow to fill the printable area.
    FitToPage,
    /// A percentage, 10..=400.
    Percent(u16),
}

/// Why a print request cannot be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintError {
    NoPrinter,
    Copies,
    Scale,
    Range(PageRangeError),
    NothingToPrint,
}

impl fmt::Display for PrintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoPrinter => f.write_str("choose a printer"),
            Self::Copies => f.write_str("copies must be between 1 and 999"),
            Self::Scale => f.write_str("scale must be between 10% and 400%"),
            Self::Range(error) => write!(f, "{error}"),
            Self::NothingToPrint => f.write_str("there are no pages to print"),
        }
    }
}

impl std::error::Error for PrintError {}

/// The user's print choices. Sending the job to a printer is the job of the
/// print back end; this type only says what was asked and whether it is valid.
#[derive(Debug, Clone, PartialEq)]
pub struct PrintSettings {
    pub printer: Option<String>,
    pub copies: u16,
    pub paper: PaperSize,
    pub orientation: Orientation,
    pub scale: PrintScale,
    /// Empty means every page.
    pub range_text: String,
    pub two_sided: bool,
    pub collate: bool,
}

impl Default for PrintSettings {
    fn default() -> Self {
        Self {
            printer: None,
            copies: 1,
            paper: PaperSize::A4,
            orientation: Orientation::Portrait,
            scale: PrintScale::FitToPage,
            range_text: String::new(),
            two_sided: false,
            collate: true,
        }
    }
}

impl PrintSettings {
    /// Checks the settings for a document of `page_count` pages and returns
    /// the 0-based pages to print, in order.
    pub fn validate(&self, page_count: usize) -> Result<Vec<usize>, PrintError> {
        if self
            .printer
            .as_deref()
            .is_none_or(|name| name.trim().is_empty())
        {
            return Err(PrintError::NoPrinter);
        }
        if !(1..=999).contains(&self.copies) {
            return Err(PrintError::Copies);
        }
        if let PrintScale::Percent(percent) = self.scale
            && !(10..=400).contains(&percent)
        {
            return Err(PrintError::Scale);
        }
        let pages = if self.range_text.trim().is_empty() {
            (0..page_count).collect()
        } else {
            PageRange::parse(&self.range_text)
                .and_then(|range| range.pages(page_count))
                .map_err(PrintError::Range)?
        };
        if pages.is_empty() {
            return Err(PrintError::NothingToPrint);
        }
        Ok(pages)
    }
}
