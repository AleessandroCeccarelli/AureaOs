// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    collections::BTreeMap,
    sync::Mutex,
};

use aurea_font_services::{
    CoverageStatus, FontCatalog, FontCoverageProvider, FontFaceHandle, FontFaceId,
    FontServiceResult,
};

/// Lazily parsed HarfRust faces for one immutable catalog generation.
pub(super) struct HarfRustCoverage {
    faces: BTreeMap<FontFaceId, FontFaceHandle>,
    parsed_faces: Mutex<BTreeMap<FontFaceId, Option<harfrust::Font>>>,
}

impl HarfRustCoverage {
    pub(super) fn new(catalog: &FontCatalog) -> Self {
        let faces = catalog
            .faces()
            .filter_map(|info| catalog.face(info.id).map(|face| (info.id, face)))
            .collect();
        Self {
            faces,
            parsed_faces: Mutex::new(BTreeMap::new()),
        }
    }
}

impl FontCoverageProvider for HarfRustCoverage {
    fn coverage(
        &self,
        _catalog: &FontCatalog,
        face_id: FontFaceId,
        grapheme: &str,
    ) -> FontServiceResult<CoverageStatus> {
        let Some(face) = self.faces.get(&face_id) else {
            return Ok(CoverageStatus::Missing);
        };
        let Ok(mut parsed_faces) = self.parsed_faces.lock() else {
            return Ok(CoverageStatus::Unverified);
        };
        let font = parsed_faces.entry(face_id).or_insert_with(|| {
            harfrust::Font::new(face.font_data().to_vec(), face.info().face_index)
        });
        let Some(font) = font.as_ref() else {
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
