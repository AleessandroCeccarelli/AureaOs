// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::fmt;

use aurea_conspectus_core::DocumentError;

/// Why a page operation could not be done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PagesError {
    /// The file could not be opened (see the inner reason).
    Document(DocumentError),
    /// A page number is beyond the end of the document.
    PageOutOfRange { page: usize, count: usize },
    /// The operation would leave the document without pages.
    NoPagesLeft,
    /// The same page was named twice.
    DuplicatePage(usize),
    /// The result could not be written.
    Write,
}

impl fmt::Display for PagesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Document(error) => error.fmt(f),
            Self::PageOutOfRange { page, count } => {
                write!(
                    f,
                    "page {} does not exist (the document has {count})",
                    page + 1
                )
            }
            Self::NoPagesLeft => f.write_str("a document needs at least one page"),
            Self::DuplicatePage(page) => write!(f, "page {} was named twice", page + 1),
            Self::Write => f.write_str("the result could not be written"),
        }
    }
}

impl std::error::Error for PagesError {}

impl From<DocumentError> for PagesError {
    fn from(error: DocumentError) -> Self {
        Self::Document(error)
    }
}
