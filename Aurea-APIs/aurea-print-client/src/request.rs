// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Print Client
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::{
    PrintClientError,
    ipp::{RequestBuilder, ValueTag},
};

/// One or two sided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sides {
    OneSided,
    /// Flip on the long edge (books).
    TwoSidedLongEdge,
    /// Flip on the short edge (notepads).
    TwoSidedShortEdge,
}

impl Sides {
    const fn keyword(self) -> &'static str {
        match self {
            Self::OneSided => "one-sided",
            Self::TwoSidedLongEdge => "two-sided-long-edge",
            Self::TwoSidedShortEdge => "two-sided-short-edge",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Portrait,
    Landscape,
}

/// How pages are sized onto the paper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scale {
    /// The printer's own default.
    Default,
    /// Shrink or grow to the printable area.
    Fit,
    /// A percentage, 10..=400.
    Percent(u16),
}

/// What to print and how. The document itself is passed separately.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintRequest {
    /// Queue name; see [`valid_printer_name`].
    pub printer: String,
    pub job_name: String,
    /// 1..=999.
    pub copies: u16,
    pub sides: Sides,
    pub orientation: Orientation,
    /// A paper keyword from [`crate::Printer::media`]; `None` for the
    /// printer's default.
    pub media: Option<String>,
    /// 1-based inclusive page ranges; empty means every page.
    pub page_ranges: Vec<(u32, u32)>,
    pub collate: bool,
    pub scale: Scale,
}

impl PrintRequest {
    pub fn new(printer: impl Into<String>, job_name: impl Into<String>) -> Self {
        Self {
            printer: printer.into(),
            job_name: job_name.into(),
            copies: 1,
            sides: Sides::OneSided,
            orientation: Orientation::Portrait,
            media: None,
            page_ranges: Vec::new(),
            collate: true,
            scale: Scale::Default,
        }
    }

    /// Refuses a request that should never reach the service.
    pub fn validate(&self) -> Result<(), PrintClientError> {
        let invalid = PrintClientError::Invalid;
        if !valid_printer_name(&self.printer) {
            return Err(invalid("the printer name is not valid"));
        }
        if !(1..=999).contains(&self.copies) {
            return Err(invalid("copies must be between 1 and 999"));
        }
        if let Scale::Percent(percent) = self.scale
            && !(10..=400).contains(&percent)
        {
            return Err(invalid("scale must be between 10% and 400%"));
        }
        if self.page_ranges.len() > 64
            || self
                .page_ranges
                .iter()
                .any(|&(from, to)| from == 0 || from > to || to > 1_000_000)
        {
            return Err(invalid("the page ranges are not valid"));
        }
        if let Some(media) = &self.media
            && (media.is_empty()
                || media.len() > 255
                || !media
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.')))
        {
            return Err(invalid("the paper name is not valid"));
        }
        Ok(())
    }

    /// The job attributes, after the operation attributes.
    pub(crate) fn add_job_attributes(&self, builder: &mut RequestBuilder) {
        builder.integer("copies", i32::from(self.copies));
        builder.text(ValueTag::KEYWORD, "sides", self.sides.keyword());
        builder.enumeration(
            "orientation-requested",
            match self.orientation {
                Orientation::Portrait => 3,
                Orientation::Landscape => 4,
            },
        );
        builder.text(
            ValueTag::KEYWORD,
            "multiple-document-handling",
            if self.collate {
                "separate-documents-collated-copies"
            } else {
                "separate-documents-uncollated-copies"
            },
        );
        if let Some(media) = &self.media {
            builder.text(ValueTag::KEYWORD, "media", media);
        }
        for (index, &(from, to)) in self.page_ranges.iter().enumerate() {
            // The first range names the attribute; the rest are more values of it.
            let name = if index == 0 { "page-ranges" } else { "" };
            builder.range(name, from as i32, to as i32);
        }
        match self.scale {
            Scale::Default => {}
            Scale::Fit => {
                builder.text(ValueTag::KEYWORD, "print-scaling", "fit");
            }
            Scale::Percent(percent) => {
                builder.integer("scaling", i32::from(percent));
            }
        }
    }
}

/// CUPS queue names: 1..=127 characters, no spaces, slashes, `#`, `?` or
/// control characters. The name goes into the request path, so this also
/// keeps the HTTP request well-formed.
pub fn valid_printer_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 127
        && name
            .chars()
            .all(|c| c.is_ascii_graphic() && !matches!(c, '/' | '#' | '?' | '%' | '\\'))
}
