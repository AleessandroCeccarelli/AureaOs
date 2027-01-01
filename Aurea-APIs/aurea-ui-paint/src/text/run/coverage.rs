// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_font_services::{
    CoverageStatus, FontCatalog, FontCoverageProvider, FontFaceId, FontServiceResult,
};

/// HarfRust-backed proof that one complete grapheme shapes without .notdef.
pub(super) struct HarfRustCoverage;

impl FontCoverageProvider for HarfRustCoverage {
    fn coverage(
        &self,
        catalog: &FontCatalog,
        face_id: FontFaceId,
        grapheme: &str,
    ) -> FontServiceResult<CoverageStatus> {
        let Some(face) = catalog.face(face_id) else {
            return Ok(CoverageStatus::Missing);
        };
        let Some(font) = harfrust::Font::new(
            face.font_data().to_vec(),
            face.info().face_index,
        ) else {
            return Ok(CoverageStatus::Unverified);
        };
        let shaper_font = harfrust::ShaperFont::new(&font);
        let mut buffer = harfrust::Buffer::new();
        buffer.push_str(grapheme);
        buffer.guess_segment_properties();
        if harfrust::shape(
            &shaper_font,
            &mut buffer,
            harfrust::ShapeOptions::new(),
        )
        .is_err()
        {
            return Ok(CoverageStatus::Unverified);
        }
        let glyphs = buffer.glyph_infos();
        if glyphs.is_empty() || glyphs.iter().any(|glyph| glyph.glyph_id == 0) {
            return Ok(CoverageStatus::Missing);
        }
        Ok(CoverageStatus::Covered)
    }
}
