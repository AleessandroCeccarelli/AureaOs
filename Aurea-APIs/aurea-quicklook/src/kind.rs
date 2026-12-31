// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Quick Look
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::DocumentKind;

/// The kinds of file Quick Look knows how to present.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewKind {
    Image,
    Pdf,
    Text,
    Word,
    Spreadsheet,
    Presentation,
    Audio,
    Video,
}

impl From<DocumentKind> for PreviewKind {
    fn from(kind: DocumentKind) -> Self {
        match kind {
            DocumentKind::Image(_) => Self::Image,
            DocumentKind::Pdf => Self::Pdf,
            DocumentKind::Text => Self::Text,
        }
    }
}
