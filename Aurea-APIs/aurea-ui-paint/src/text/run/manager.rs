// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{collections::BTreeMap, sync::Arc};

use aurea_font_services::{FontCatalog, FontFaceId};
use unicode_segmentation::UnicodeSegmentation;

use crate::{Canvas, Color, TextError};

use super::{coverage::HarfRustCoverage, resolver};

/// Coordinates per-face renderers for one immutable shared catalog
/// generation.
pub struct TextRunManager {
    catalog: Arc<FontCatalog>,
    size: f32,
    primary_face: FontFaceId,
    coverage: HarfRustCoverage,
    faces: BTreeMap<FontFaceId, super::super::TextFace>,
}

impl TextRunManager {
    /// Creates a renderer manager from the shared AureaOS font catalog.
    pub fn new(catalog: Arc<FontCatalog>, size: f32) -> Result<Self, TextError> {
        let primary = catalog.primary_face().ok_or(TextError::NoSystemFont)?;
        Self::new_with_primary_face(catalog, primary.info().id, size)
    }

    /// Creates a renderer using a caller-selected catalog face as the
    /// preferred text face while preserving the original immutable snapshot.
    pub fn new_with_primary_face(
        catalog: Arc<FontCatalog>,
        primary_face: FontFaceId,
        size: f32,
    ) -> Result<Self, TextError> {
        let catalog = Arc::new(
            catalog
                .with_primary_face(primary_face)
                .map_err(|_| TextError::NoSystemFont)?,
        );
        let primary = catalog.face(primary_face).ok_or(TextError::NoSystemFont)?;
        let primary_renderer = super::super::TextFace::from_handle(&primary, size)?;
        let coverage = HarfRustCoverage::new(&catalog);
        let mut faces = BTreeMap::new();
        faces.insert(primary_face, primary_renderer);
        Ok(Self {
            catalog,
            size,
            primary_face,
            coverage,
            faces,
        })
    }

    /// Measures a line using the same whole-grapheme face resolution as draw.
    pub fn measure(&mut self, text: &str) -> Result<f32, TextError> {
        let runs = resolver::resolve_runs(&self.catalog, text, &self.coverage)
            .map_err(|_| TextError::FontResolutionFailed)?;
        let mut width = 0.0;
        for run in runs {
            self.ensure_face(run.face_id)?;
            let face = self
                .faces
                .get(&run.face_id)
                .ok_or(TextError::NoSystemFont)?;
            width += face.measure(&run.text);
        }
        Ok(width)
    }

    /// Shortens text with an ellipsis without splitting extended grapheme
    /// clusters, using the same fallback-aware metrics as drawing.
    pub fn fit(&mut self, text: &str, max_width: f32) -> Result<String, TextError> {
        if self.measure(text)? <= max_width {
            return Ok(text.to_owned());
        }
        let mut graphemes: Vec<&str> =
            UnicodeSegmentation::graphemes(text, true).collect();
        while graphemes.pop().is_some() {
            let candidate = graphemes.concat() + "…";
            if self.measure(&candidate)? <= max_width {
                return Ok(candidate);
            }
        }
        Ok(String::new())
    }

    /// Draws contiguous same-face runs, preserving shaping context within
    /// each run.
    pub fn draw(
        &mut self,
        canvas: &mut Canvas,
        x: f32,
        baseline_y: f32,
        text: &str,
        color: Color,
    ) -> Result<(), TextError> {
        let runs = resolver::resolve_runs(&self.catalog, text, &self.coverage)
            .map_err(|_| TextError::FontResolutionFailed)?;
        let mut pen = x;
        for run in runs {
            self.ensure_face(run.face_id)?;
            let face = self
                .faces
                .get_mut(&run.face_id)
                .ok_or(TextError::NoSystemFont)?;
            let advance = face.measure(&run.text);
            face.draw(canvas, pen, baseline_y, &run.text, color);
            pen += advance;
        }
        Ok(())
    }

    /// Returns the logical line metrics of the curated primary face.
    pub fn primary_metrics(&self) -> Result<(f32, f32), TextError> {
        let face = self
            .faces
            .get(&self.primary_face)
            .ok_or(TextError::NoSystemFont)?;
        Ok((face.ascent(), face.line_height()))
    }

    fn ensure_face(&mut self, face_id: FontFaceId) -> Result<(), TextError> {
        if self.faces.contains_key(&face_id) {
            return Ok(());
        }
        let handle = self.catalog.face(face_id).ok_or(TextError::NoSystemFont)?;
        let renderer = super::super::TextFace::from_handle(&handle, self.size)?;
        self.faces.insert(face_id, renderer);
        Ok(())
    }
}
