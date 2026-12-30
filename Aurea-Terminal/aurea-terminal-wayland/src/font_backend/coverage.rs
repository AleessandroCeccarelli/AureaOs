// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal font backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! HarfRust-backed, whole-grapheme coverage adapter for the shared font service.

use aurea_font_services::{
    CoverageStatus, FontFaceHandle, FontFaceParser, FontServiceError, FontServiceResult,
    ParsedFontFace,
};

use super::{face::Face, shaping};
use crate::TextDirection;

/// Immutable source retained by the shared generation-aware parsed-face cache.
pub(super) struct ParsedCoverageFace {
    bytes: Vec<u8>,
    face_index: u32,
}

impl ParsedFontFace for ParsedCoverageFace {
    fn shape_cluster_coverage(&self, grapheme: &str) -> FontServiceResult<CoverageStatus> {
        if grapheme.is_empty() {
            return Err(FontServiceError::EmptyGrapheme);
        }
        let face = Face::from_bytes(self.bytes.clone(), self.face_index)
            .map_err(|_| FontServiceError::MissingGlyphCoverage)?;
        let glyphs = shaping::shape(&face, grapheme, TextDirection::Auto)
            .ok_or(FontServiceError::MissingGlyphCoverage)?;

        if glyphs.is_empty()
            || glyphs
                .iter()
                .any(|glyph| glyph.is_missing() || glyph.cluster != 0)
        {
            return Ok(CoverageStatus::Missing);
        }

        // Every glyph must belong to the same shaped cluster. This rejects
        // scalar-by-scalar success where a multi-scalar grapheme was split.
        Ok(CoverageStatus::Covered)
    }
}

/// Parser adapter. HarfRust remains private to Terminal; only the shared
/// coverage result crosses the font-services boundary.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct HarfRustCoverageParser;

impl FontFaceParser for HarfRustCoverageParser {
    type Parsed = ParsedCoverageFace;

    fn parse(&self, face: &FontFaceHandle) -> FontServiceResult<Self::Parsed> {
        Ok(ParsedCoverageFace {
            bytes: face.font_data().to_vec(),
            face_index: face.info().face_index,
        })
    }

    fn retained_bytes(&self, parsed: &Self::Parsed) -> usize {
        parsed.bytes.len()
    }
}
