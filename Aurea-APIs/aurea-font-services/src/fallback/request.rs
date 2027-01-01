// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::face::{FontFaceHandle, FontFaceStyle, FontWeight};
};

/// Preferred face characteristics. Matching order is owned by the catalog.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FontRequest {
    pub family: Option<String>,
    pub weight: Option<FontWeight>,
    pub style: Option<FontFaceStyle>,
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

/// Result of checking a complete grapheme against a face's character map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverageStatus {
    Covered,
    Missing,
    Unverified,
}

/// Face choice and explicit coverage knowledge for the requested cluster.
#[derive(Debug, Clone)]
pub struct FallbackResult {
    pub face: Option<FontFaceHandle>,
    pub coverage: CoverageStatus,
}

/// Aurea-owned seam for shaping-aware, whole-grapheme coverage.
///
/// `Covered` is valid only when the backend can establish that the complete
/// cluster is represented by the shaped output. A cmap hit for each scalar
/// independently is insufficient for combining sequences, variation
