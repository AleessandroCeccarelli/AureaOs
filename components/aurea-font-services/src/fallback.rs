// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::face::{FontFaceHandle, FontWeight};

/// Preferred face characteristics. Matching order is owned by the catalog.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FontRequest {
    pub family: Option<String>,
    pub weight: Option<FontWeight>,
    pub language: Option<String>,
    pub script: Option<String>,
}

/// Fallback query for one complete extended grapheme cluster.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackRequest<'a> {
    pub grapheme: &'a str,
    pub language: Option<&'a str>,
    pub script: Option<&'a str>,
    pub emoji_presentation: bool,
}

/// Explicit policy for clusters not covered by any available face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingGlyphPolicy {
    ReportMissing,
    UsePrimaryMissingGlyph,
}

/// A successful face choice or an explicit missing-coverage outcome.
#[derive(Debug, Clone)]
pub struct FallbackResult {
    pub face: Option<FontFaceHandle>,
    pub covers_complete_cluster: bool,
}
