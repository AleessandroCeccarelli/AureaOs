// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::{catalog::FontCatalog, face::{FontFaceHandle, FontFaceId, FontWeight}};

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


/// Aurea-owned seam for parser-backed cmap coverage.
///
/// Implementations inspect one complete extended grapheme cluster. The
/// concrete parser type remains private to the adapter; this trait is the
/// stable service boundary used by the catalog and its tests.
pub trait FontCoverageProvider: Send + Sync {
    fn coverage(
        &self,
        catalog: &FontCatalog,
        face_id: FontFaceId,
        grapheme: &str,
    ) -> crate::FontServiceResult<CoverageStatus>;
}

/// Parsed backend face capable of conservatively checking a complete grapheme.
/// Implementations must not report `Covered` from scalar cmap membership alone
/// when the cluster requires shaping, variation handling or emoji composition.
pub trait ParsedFontFace: Send + Sync {
    fn coverage(&self, grapheme: &str) -> crate::FontServiceResult<CoverageStatus>;
}
