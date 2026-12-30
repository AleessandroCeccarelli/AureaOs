// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::{
    catalog::FontCatalog,
    face::{FontFaceHandle, FontFaceId, FontFaceStyle, FontWeight},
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
/// selectors, emoji modifiers, flags, keycaps or ZWJ sequences. Backends that
/// cannot prove complete-cluster output must return `Unverified`.
///
/// The concrete parser and shaper types remain private to the adapter.
pub trait FontCoverageProvider: Send + Sync {
    fn coverage(
        &self,
        catalog: &FontCatalog,
        face_id: FontFaceId,
        grapheme: &str,
    ) -> crate::FontServiceResult<CoverageStatus>;
}

/// Parsed backend face capable of verifying the shaped output for one complete
/// extended grapheme cluster. Implementations must not report `Covered` from
/// scalar cmap membership alone. `Unverified` is the safe result whenever the
/// backend cannot establish complete-cluster output.
pub trait ParsedFontFace: Send + Sync {
    fn shape_cluster_coverage(&self, grapheme: &str) -> crate::FontServiceResult<CoverageStatus>;
}
