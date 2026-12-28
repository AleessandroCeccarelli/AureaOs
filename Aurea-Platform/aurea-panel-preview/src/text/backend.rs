// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

use std::path::PathBuf;

use aurea_font_services::{CatalogGeneration, FontCatalog, FontFaceHandle};

/// Bounded, immutable font resources for the preview renderer.
pub(crate) struct PreviewFontBackend {
    pub(crate) face: FontFaceHandle,
    pub(crate) rasterizer: fontdue::Font,
}

impl PreviewFontBackend {
    pub(crate) fn load() -> Result<Self, String> {
        let root = std::env::var_os("AUREA_FONT_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/usr/share/fonts/aureaos"));
        let catalog = FontCatalog::load_curated(&root, CatalogGeneration(1))
            .map_err(|error| format!("load AureaOS font catalog: {error:?}"))?;
        let face = catalog
            .primary_face()
            .ok_or_else(|| "AureaOS font catalog has no primary face".to_owned())?;
        let rasterizer = fontdue::Font::from_bytes(
            face.font_data().to_vec(),
            fontdue::FontSettings {
                collection_index: face.info().face_index,
                ..fontdue::FontSettings::default()
            },
        )
        .map_err(|error| format!("parse primary UI font: {error}"))?;
        Ok(Self { face, rasterizer })
    }
}
