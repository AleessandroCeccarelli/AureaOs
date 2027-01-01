// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{collections::BTreeMap, sync::Arc};

use aurea_desktop_api::fonts::FontCatalogProvider;
use aurea_font_services::{
    CatalogGeneration, FontCatalog, FontCatalogBuilder, FontEmojiSupport,
    FontFaceId, FontFaceInfo, FontFaceStyle, FontVariationAxis, FontWeight,
};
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
    /// Creates a renderer snapshot using the catalog's canonical primary face.
    pub fn from_provider(
        provider: &dyn FontCatalogProvider,
        size: f32,
    ) -> Result<Self, TextError> {
        let (generation, primary_face) = provider.primary_face().map_err(|_| TextError::NoSystemFont)?;
        Self::from_provider_at_generation(provider, generation, primary_face, size)
    }

    /// Creates a renderer snapshot with a named family as its preferred face.
    /// The catalog authority still supplies every fallback face and its role.
    pub fn from_provider_with_family(
        provider: &dyn FontCatalogProvider,
        family: &str,
        size: f32,
    ) -> Result<Self, TextError> {
        let (generation, canonical_primary) =
            provider.primary_face().map_err(|_| TextError::NoSystemFont)?;
        let mut cursor = None;
        let mut selected: Option<(u16, aurea_desktop_api::fonts::FontFaceId)> = None;
        for _ in 0..8 {
            let page = provider
                .list_faces(Some(generation), cursor.as_deref(), 64)
                .map_err(|_| TextError::NoSystemFont)?;
            if page.generation != generation || page.faces.len() > 64 {
                return Err(TextError::NoSystemFont);
            }
            for face in page.faces {
                if face.family.eq_ignore_ascii_case(family)
                    && face.style == aurea_desktop_api::fonts::FontStyle::Normal
                {
                    let score = face.weight.abs_diff(400);
                    if selected.is_none_or(|(best, _)| score < best) {
                        selected = Some((score, face.id));
                    }
                }
            }
            if page.done {
                break;
            }
            cursor = page.next_cursor;
            if cursor.as_deref().is_none_or(str::is_empty) {
                return Err(TextError::NoSystemFont);
            }
        }
        let primary = selected.map_or(canonical_primary, |(_, id)| id);
        Self::from_provider_at_generation(provider, generation, primary, size)
    }

    fn from_provider_at_generation(
        provider: &dyn FontCatalogProvider,
        generation: aurea_desktop_api::fonts::FontCatalogGeneration,
        primary_face: aurea_desktop_api::fonts::FontFaceId,
        size: f32,
    ) -> Result<Self, TextError> {
        let first = provider
            .list_faces(Some(generation), None, 64)
            .map_err(|_| TextError::NoSystemFont)?;
        if first.generation != generation {
            return Err(TextError::NoSystemFont);
        }
        let mut builder = FontCatalogBuilder::new(CatalogGeneration(generation.0));
        let mut cursor = first.next_cursor.clone();
        let mut page = first;
        let mut face_count = 0usize;
        let mut page_count = 0usize;

        loop {
            page_count = page_count.saturating_add(1);
            if page_count > 8 || page.faces.len() > 64 {
                return Err(TextError::NoSystemFont);
            }
            for descriptor in page.faces {
                let data = provider
                    .open_face(generation, descriptor.id)
                    .map_err(|_| TextError::NoSystemFont)?;
                if data.generation != generation
                    || data.face_id != descriptor.id
                    || data.face_index != descriptor.face_index
                    || descriptor.id.0 == 0
                {
                    return Err(TextError::NoSystemFont);
                }
                let info = FontFaceInfo {
                    id: FontFaceId(descriptor.id.0),
                    family: descriptor.family,
                    style_name: descriptor.style_name,
                    style: match descriptor.style {
                        aurea_desktop_api::fonts::FontStyle::Normal => FontFaceStyle::Normal,
                        aurea_desktop_api::fonts::FontStyle::Italic => FontFaceStyle::Italic,
                        aurea_desktop_api::fonts::FontStyle::Oblique => FontFaceStyle::Oblique,
                    },
                    weight: FontWeight(descriptor.weight),
                    emoji_support: match descriptor.emoji_support {
                        aurea_desktop_api::fonts::FontEmojiSupport::Unspecified => FontEmojiSupport::Unspecified,
                        aurea_desktop_api::fonts::FontEmojiSupport::Monochrome => FontEmojiSupport::Monochrome,
                        aurea_desktop_api::fonts::FontEmojiSupport::Color => FontEmojiSupport::Color,
                    },
                    source_id: format!("aureaos-provider-face-{}", descriptor.id.0),
                    // Renderer snapshots do not own provenance or licensing UI.
                    upstream_url: None,
                    license_id: None,
                    license_path: None,
                    variation_axes: descriptor.variation_axes.into_iter().map(|axis| {
                        FontVariationAxis {
                            tag: axis.tag,
                            minimum: axis.minimum,
                            default: axis.default,
                            maximum: axis.maximum,
                        }
                    }).collect(),
                    face_index: data.face_index,
                };
                builder
                    .add_face(info, data.bytes, descriptor.id.0 == primary_face.0)
                    .map_err(|_| TextError::NoSystemFont)?;
                face_count = face_count.saturating_add(1);
                if face_count > 512 {
                    return Err(TextError::NoSystemFont);
                }
            }

            if page.done {
                break;
            }
            let next = cursor.take().filter(|value| !value.is_empty()).ok_or(TextError::NoSystemFont)?;
            page = provider
                .list_faces(Some(generation), Some(&next), 64)
                .map_err(|_| TextError::NoSystemFont)?;
            if page.generation != generation || page.next_cursor.as_deref() == Some(next.as_str()) {
                return Err(TextError::NoSystemFont);
            }
            cursor = page.next_cursor.clone();
        }

        let catalog = builder.build().map_err(|_| TextError::NoSystemFont)?;
        Self::new_with_primary_face(Arc::new(catalog), FontFaceId(primary_face.0), size)
    }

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
        let mut graphemes: Vec<&str> = UnicodeSegmentation::graphemes(text, true).collect();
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
