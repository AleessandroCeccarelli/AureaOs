// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use std::collections::BTreeMap;

use aurea_font_services::{
    CoverageStatus, FontCatalog, FontCoverageProvider, FontFaceId, FontServiceResult,
};

/// Parsed HarfRust faces, built once for one immutable catalog generation.
pub(super) struct HarfRustCoverage {
    parsed_faces: BTreeMap<FontFaceId, Option<harfrust::Font>>,
}

impl HarfRustCoverage {
    pub(super) fn new(catalog: &FontCatalog) -> Self {
        let parsed_faces = catalog
            .faces()
            .map(|info| {
                let font = catalog.face(info.id).and_then(|face| {
                    harfrust::Font::new(face.font_data().to_vec(), face.info().face_index)
                });
                (info.id, font)
            })
            .collect();
        Self { parsed_faces }
    }
}

impl FontCoverageProvider for HarfRustCoverage {
    fn coverage(
        &self,
        _catalog: &FontCatalog,
        face_id: FontFaceId,
        grapheme: &str,
    ) -> FontServiceResult<CoverageStatus> {
        let Some(Some(font)) = self.parsed_faces.get(&face_id) else {
            return Ok(CoverageStatus::Unverified);
        };
        let shaper_font = harfrust::ShaperFont::new(font);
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
