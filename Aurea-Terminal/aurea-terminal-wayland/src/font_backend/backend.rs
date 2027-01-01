// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal font backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Font backend manager: composes discovery, family choice, shaping,
//! rasterization and caching behind the Aurea-owned [`TextShaper`] contract.

use std::path::PathBuf;

use aurea_desktop_api::emoji::prefers_emoji_presentation;
use aurea_desktop_api::fonts::FontCatalogProvider;
use aurea_font_client::{FontCatalogClient, FontCatalogSnapshot};
use aurea_font_services::{
    CachedFontCoverage, FallbackRequest, FontCatalog, FontCoverageProvider, MissingGlyphPolicy,
};

use super::cache::{GlyphCache, GlyphKey};
use super::coverage::HarfRustCoverageParser;
use super::discovery::{self, FontCandidate};
use super::error::FontBackendError;
use super::family::{self, FamilySelection, FontFamily};
use super::metrics::{self, CellMetrics};
use super::raster::Rasterizer;
use super::shaping::{self, ShapedGlyph};
use crate::{GlyphBitmap, PositionedGlyph, ShapedTextRun, TextRun, TextShaper, TextShaperError};

/// Default terminal font size in pixels.
pub const DEFAULT_FONT_SIZE_PX: f32 = 15.0;

/// Caller-visible font settings.
#[derive(Debug, Clone, PartialEq)]
pub struct FontBackendConfig {
    /// Resolved system font family supplied by AureaOS appearance settings.
    /// `None` uses the shared catalog's declared system primary family.
    pub family: Option<String>,
    pub size_px: f32,
    /// Explicit developer font directories. Empty uses the curated AureaOS catalog.
    pub directories: Vec<PathBuf>,
}

impl Default for FontBackendConfig {
    fn default() -> Self {
        Self {
            family: None,
            size_px: DEFAULT_FONT_SIZE_PX,
            directories: Vec::new(),
        }
    }
}

pub struct FontBackend {
    family: FontFamily,
    rasterizer: Rasterizer,
    cache: GlyphCache,
    size_px: f32,
    metrics: CellMetrics,
    catalog: Option<std::sync::Arc<FontCatalog>>,
    coverage: Option<CachedFontCoverage<HarfRustCoverageParser>>,
}

/// A glyph assigned to a terminal cell and the face that provides it.
struct PlacedGlyph {
    cell: usize,
    face: usize,
    glyph: ShapedGlyph,
}

impl FontBackend {
    pub fn new(config: &FontBackendConfig) -> Result<Self, FontBackendError> {
        let client = FontCatalogClient::session()
            .map_err(|_| FontBackendError::NoMonospaceFont)?;
        Self::with_provider(config, &client)
    }

    /// Builds the grid renderer from the application's shared catalog client.
    pub fn with_provider(
        config: &FontBackendConfig,
        provider: &dyn FontCatalogProvider,
    ) -> Result<Self, FontBackendError> {
        let size_px = metrics::validate_size(config.size_px)?;
        if !config.directories.is_empty() {
            let candidates = discovery::discover(&config.directories);
            return Self::from_candidates(&candidates, config.family.as_deref(), size_px);
        }

        let snapshot = FontCatalogSnapshot::load(provider)
            .map_err(|_| FontBackendError::NoMonospaceFont)?;
        Self::with_snapshot(config, &snapshot)
    }

    /// Builds the grid renderer from an already validated immutable snapshot.
    pub fn with_snapshot(
        config: &FontBackendConfig,
        snapshot: &FontCatalogSnapshot,
    ) -> Result<Self, FontBackendError> {
        let size_px = metrics::validate_size(config.size_px)?;
        if !config.directories.is_empty() {
            return Err(FontBackendError::InvalidConfiguration);
        }
        let catalog = snapshot.catalog();
        let family = FontFamily::from_catalog(&catalog, config.family.as_deref())?;
        let coverage = CachedFontCoverage::new(HarfRustCoverageParser, 16, 128 * 1024 * 1024)
            .map_err(|_| FontBackendError::NoMonospaceFont)?;
        let metrics = metrics::cell_metrics(family.primary(), size_px)?;
        Ok(Self {
            family,
            rasterizer: Rasterizer::default(),
            cache: GlyphCache::default(),
            size_px,
            metrics,
            catalog: Some(catalog),
            coverage: Some(coverage),
        })
    }

    pub(super) fn from_candidates(
        candidates: &[FontCandidate],
        requested_family: Option<&str>,
        size_px: f32,
    ) -> Result<Self, FontBackendError> {
        let size_px = metrics::validate_size(size_px)?;
        let selection: FamilySelection = family::select(candidates, requested_family)?;
        let family = FontFamily::load(&selection)?;
        let metrics = metrics::cell_metrics(family.primary(), size_px)?;
        Ok(Self {
            family,
            rasterizer: Rasterizer::default(),
            cache: GlyphCache::default(),
            size_px,
            metrics,
            catalog: None,
            coverage: None,
        })
    }

    pub fn metrics(&self) -> CellMetrics {
        self.metrics
    }

    pub fn size_px(&self) -> f32 {
        self.size_px
    }

    /// Change the font size; cell metrics change and cached glyphs are dropped.
    pub fn set_size_px(&mut self, size_px: f32) -> Result<CellMetrics, FontBackendError> {
        let size_px = metrics::validate_size(size_px)?;
        self.metrics = metrics::cell_metrics(self.family.primary(), size_px)?;
        self.size_px = size_px;
        self.cache.clear();
        Ok(self.metrics)
    }

    pub fn cached_glyph_count(&self) -> usize {
        self.cache.len()
    }

    pub fn cached_glyph_bytes(&self) -> usize {
        self.cache.bytes()
    }

    /// Place every glyph of `run` on the cell grid, using fallback faces for
    /// cells the primary face cannot draw.
    fn place_glyphs(
        &self,
        run: &TextRun<'_>,
        text: &str,
        cell_starts: &[usize],
        primary_face: usize,
    ) -> Result<Vec<PlacedGlyph>, TextShaperError> {
        let face = self
            .family
            .face(primary_face)
            .ok_or(TextShaperError::FontUnavailable)?;
        let shaped =
            shaping::shape(face, text, run.direction).ok_or(TextShaperError::BackendUnavailable)?;
        let cell_of = |cluster: usize| cell_starts.partition_point(|start| *start <= cluster) - 1;

        let mut missing = vec![false; run.cells.len()];
        for glyph in &shaped {
            if glyph.is_missing() {
                missing[cell_of(glyph.cluster)] = true;
            }
        }
        let mut placed: Vec<PlacedGlyph> = Vec::with_capacity(shaped.len());
        for glyph in shaped {
            let cell = cell_of(glyph.cluster);
            if !missing[cell] {
                placed.push(PlacedGlyph {
                    cell,
                    face: primary_face,
                    glyph,
                });
            }
        }
        for (cell, is_missing) in missing.iter().enumerate() {
            if !is_missing {
                continue;
            }
            let replacement = self.fallback_for_cell(run.cells[cell].text, run);
            match replacement {
                Some((face, glyphs)) => placed.extend(
                    glyphs
                        .into_iter()
                        .map(|glyph| PlacedGlyph { cell, face, glyph }),
                ),
                // No face can draw it: keep the primary `.notdef` box as the visible signal.
                None => {
                    let glyphs = shaping::shape(face, run.cells[cell].text, run.direction)
                        .ok_or(TextShaperError::BackendUnavailable)?;
                    placed.extend(glyphs.into_iter().map(|glyph| PlacedGlyph {
                        cell,
                        face: primary_face,
                        glyph,
                    }));
                }
            }
        }
        placed.sort_by_key(|entry| entry.cell);
        Ok(placed)
    }

    fn fallback_for_cell(
        &self,
        cell_text: &str,
        run: &TextRun<'_>,
    ) -> Option<(usize, Vec<ShapedGlyph>)> {
        if let (Some(catalog), Some(coverage)) = (&self.catalog, &self.coverage) {
            let request = FallbackRequest {
                grapheme: cell_text,
                language: None,
                script: None,
                emoji_presentation: prefers_emoji_presentation(cell_text),
            };
            let result = catalog
                .fallback_for_cluster_with(&request, MissingGlyphPolicy::ReportMissing, coverage)
                .ok()?;
            if result.coverage != aurea_font_services::CoverageStatus::Covered {
                return None;
            }
            let handle = result.face?;
            let index = self.family.loaded_index(handle.info().id)?;
            let face = self.family.face(index)?;
            let glyphs = shaping::shape(face, cell_text, run.direction)?;
            return (!glyphs.is_empty()
                && glyphs
                    .iter()
                    .all(|glyph| !glyph.is_missing() && glyph.cluster == 0))
            .then_some((index, glyphs));
        }

        // Explicit developer directories retain their isolated legacy
        // discovery path; production uses the shared whole-grapheme contract.
        self.family.fallback_indices().find_map(|index| {
            let face = self.family.face(index)?;
            let glyphs = shaping::shape(face, cell_text, run.direction)?;
            (!glyphs.is_empty() && glyphs.iter().all(|glyph| !glyph.is_missing()))
                .then_some((index, glyphs))
        })
    }
}

impl TextShaper for FontBackend {
    fn shape(
        &mut self,
        run: &TextRun<'_>,
        cell_width: u16,
        _cell_height: u16,
    ) -> Result<ShapedTextRun, TextShaperError> {
        run.validate().map_err(TextShaperError::InvalidInput)?;
        if cell_width == 0 {
            return Err(TextShaperError::InvalidInput(
                crate::TextRunError::InvalidCellMapping,
            ));
        }

        let mut text = String::with_capacity(run.byte_len());
        let mut cell_starts = Vec::with_capacity(run.cells.len());
        for cell in &run.cells {
            cell_starts.push(text.len());
            text.push_str(cell.text);
        }

        let choice = self.family.choose(run.style.bold, run.style.italic);
        let placed = self.place_glyphs(run, &text, &cell_starts, choice.face)?;

        let cell_pixels = i64::from(cell_width) * 64;
        let mut distinct_cells: Vec<usize> = placed.iter().map(|entry| entry.cell).collect();
        distinct_cells.dedup();

        let mut glyphs = Vec::with_capacity(placed.len());
        let mut pen_cell = usize::MAX;
        let mut pen_in_cell = 0i64;
        for entry in &placed {
            let face = self
                .family
                .face(entry.face)
                .ok_or(TextShaperError::FontUnavailable)?;
            let per_em = i64::from(shaping::units_per_em(face)).max(1);
            let scale =
                |units: i32| -> i64 { (i64::from(units) * (self.size_px * 64.0) as i64) / per_em };
            if pen_cell != entry.cell {
                pen_cell = entry.cell;
                pen_in_cell = 0;
            }

            let key = GlyphKey {
                face: entry.face,
                glyph_id: entry.glyph.glyph_id,
                synthetic_bold: choice.synthetic_bold,
                synthetic_italic: choice.synthetic_italic,
            };
            let image: Option<GlyphBitmap> = match self.cache.get(&key) {
                Some(cached) => cached.clone(),
                None => {
                    let rendered = self.rasterizer.rasterize(
                        face,
                        key.glyph_id,
                        self.size_px,
                        key.synthetic_bold,
                        key.synthetic_italic,
                    );
                    self.cache.insert(key, rendered.clone());
                    rendered
                }
            };

            let cell = &run.cells[entry.cell];
            let origin_x = (cell.column - run.start_column) as i64 * cell_pixels
                + pen_in_cell
                + scale(entry.glyph.x_offset);
            let origin_y = -scale(entry.glyph.y_offset);
            pen_in_cell += scale(entry.glyph.x_advance);

            let Some(image) = image else { continue };
            let slot = distinct_cells
                .iter()
                .position(|candidate| *candidate == entry.cell)
                .ok_or(TextShaperError::RasterizationFailed)?;
            let end_cell = distinct_cells.get(slot + 1).copied();
            let cluster_end = end_cell.map_or(text.len(), |next| cell_starts[next]);
            let covered_end = end_cell.unwrap_or(run.cells.len());
            let span: i64 = run.cells[entry.cell..covered_end]
                .iter()
                .map(|covered| i64::from(covered.column_span))
                .sum();
            glyphs.push(PositionedGlyph {
                image,
                cluster_start: cell_starts[entry.cell],
                cluster_end,
                origin_x_26_6: i32::try_from(origin_x)
                    .map_err(|_| TextShaperError::ResourceLimit)?,
                origin_y_26_6: i32::try_from(origin_y)
                    .map_err(|_| TextShaperError::ResourceLimit)?,
                advance_x_26_6: i32::try_from(span * cell_pixels)
                    .map_err(|_| TextShaperError::ResourceLimit)?,
            });
        }

        let total_span: i64 = run
            .cells
            .iter()
            .map(|cell| i64::from(cell.column_span))
            .sum();
        Ok(ShapedTextRun {
            glyphs,
            advance_x_26_6: i32::try_from(total_span * cell_pixels)
                .map_err(|_| TextShaperError::ResourceLimit)?,
        })
    }
}
