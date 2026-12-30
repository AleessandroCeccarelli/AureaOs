// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::fmt;

/// Why a page-range text was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageRangeError {
    Empty,
    Malformed,
    /// A page number is 0, or a range runs backwards.
    OutOfOrder,
    /// A page is beyond the last page of the document.
    BeyondDocument,
}

impl fmt::Display for PageRangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "enter at least one page",
            Self::Malformed => "use page numbers and ranges such as 1-3, 5",
            Self::OutOfOrder => "page numbers start at 1 and ranges must go forward",
            Self::BeyondDocument => "the document does not have that many pages",
        })
    }
}

impl std::error::Error for PageRangeError {}

/// Pages chosen for printing, as the user types them ("1-3, 5, 8-").
/// Numbers are 1-based; the result of `pages` is 0-based, ascending, unique.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRange {
    parts: Vec<(usize, Option<usize>)>,
}

impl PageRange {
    pub fn parse(text: &str) -> Result<Self, PageRangeError> {
        if text.trim().is_empty() {
            return Err(PageRangeError::Empty);
        }
        let mut parts = Vec::new();
        for piece in text.split(',') {
            let piece = piece.trim();
            if piece.is_empty() {
                return Err(PageRangeError::Malformed);
            }
            let part = match piece.split_once('-') {
                None => {
                    let page = number(piece)?;
                    (page, Some(page))
                }
                Some((from, to)) => {
                    let from = number(from.trim())?;
                    let to = to.trim();
                    if to.is_empty() {
                        (from, None)
                    } else {
                        let to = number(to)?;
                        if to < from {
                            return Err(PageRangeError::OutOfOrder);
                        }
                        (from, Some(to))
                    }
                }
            };
            parts.push(part);
        }
        Ok(Self { parts })
    }

    /// The 0-based pages to print in a document of `page_count` pages.
    pub fn pages(&self, page_count: usize) -> Result<Vec<usize>, PageRangeError> {
        let mut selected = Vec::new();
        for (from, to) in &self.parts {
            let last = to.unwrap_or(page_count);
            if *from > page_count || last > page_count {
                return Err(PageRangeError::BeyondDocument);
            }
            selected.extend((*from - 1)..last);
        }
        selected.sort_unstable();
        selected.dedup();
        Ok(selected)
    }
}

fn number(text: &str) -> Result<usize, PageRangeError> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(PageRangeError::Malformed);
    }
    match text.parse::<usize>() {
        Ok(0) => Err(PageRangeError::OutOfOrder),
        Ok(page) => Ok(page),
        Err(_) => Err(PageRangeError::BeyondDocument),
    }
}
