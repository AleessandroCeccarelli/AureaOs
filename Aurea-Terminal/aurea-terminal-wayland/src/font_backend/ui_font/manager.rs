// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal font backend
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

use aurea_font_services::{CatalogGeneration, FontCatalog, FontFaceStyle};
use aurea_ui_paint::TextRunManager;

use super::{draw, measure};
use crate::font_backend::error::FontBackendError;
use crate::font_backend::metrics::validate_size;

/// Proportional chrome typography backed by the shared AureaOS text engine.
pub struct UiFont {
    text: Mutex<TextRunManager>,
    scale: u32,
    ascent: f32,
    line_height: f32,
}

impl UiFont {
    pub fn new(size_px: f32) -> Result<Self, FontBackendError> {
        Self::with_scale(size_px, 1)
    }

    /// Build chrome typography from the requested face in the shared catalog.
    pub fn with_family(
        size_px: f32,
        scale: u32,
        family_name: Option<&str>,
    ) -> Result<Self, FontBackendError> {
        let size_px = validate_size(size_px)?;
        let scale = scale.max(1);
        let root = std::env::var_os("AUREA_FONT_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/usr/share/fonts/aureaos"));
        let catalog = FontCatalog::load_curated(&root, CatalogGeneration(1))
            .map_err(|_| FontBackendError::NoUiFont)?;
        let handle = match family_name {
            Some(name) => catalog
                .faces()
                .filter(|face| face.family.eq_ignore_ascii_case(name))
                .filter(|face| face.style == FontFaceStyle::Normal)
                .min_by_key(|face| (face.weight.0.abs_diff(400), face.id))
                .and_then(|face| catalog.face(face.id)),
            None => catalog.primary_face(),
        }
        .ok_or(FontBackendError::NoUiFont)?;
        let text = TextRunManager::new_with_primary_face(
            Arc::new(catalog),
            handle.info().id,
            size_px,
        )
        .map_err(|_| FontBackendError::NoUiFont)?;
        let (ascent, line_height) = text
            .primary_metrics()
            .map_err(|_| FontBackendError::NoUiFont)?;
        Ok(Self {
            text: Mutex::new(text),
            scale,
            ascent,
            line_height,
        })
    }

    /// Uses the catalog primary family when no resolved family is supplied.
    pub fn with_scale(size_px: f32, scale: u32) -> Result<Self, FontBackendError> {
        Self::with_family(size_px, scale, None)
    }

    /// Distance from the top of a text line to the baseline, in logical pixels.
    pub fn ascent(&self) -> f32 {
        self.ascent
    }

    pub fn line_height(&self) -> f32 {
        self.line_height
    }

    /// Width in logical pixels, measured with the same fallback path as draw.
    pub fn measure(&self, text: &str) -> f32 {
        self.text
            .lock()
            .ok()
            .map_or(0.0, |mut manager| measure::measure(&mut manager, text))
    }

    /// Text shortened with an ellipsis without splitting grapheme clusters.
    pub fn fit(&self, text: &str, max_px: f32) -> String {
        self.text
            .lock()
            .ok()
            .and_then(|mut manager| manager.fit(text, max_px).ok())
            .unwrap_or_default()
    }

    /// Draws text with its baseline at baseline_y onto the terminal BGRA frame.
    pub fn draw(
        &mut self,
        bytes: &mut [u8],
        width: u32,
        (x, baseline_y): (f32, i32),
        text: &str,
        (red, green, blue): (u8, u8, u8),
    ) {
        let Ok(mut manager) = self.text.lock() else {
            return;
        };
        draw::draw(
            &mut manager,
            bytes,
            width,
            self.scale,
            x,
            baseline_y,
            text,
            (red, green, blue),
        );
    }
}
