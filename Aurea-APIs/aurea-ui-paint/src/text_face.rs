// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

//! Compatibility-free entry point for the modular text font-source manager.

use std::path::PathBuf;

use aurea_font_services::{CatalogGeneration, FontCatalog, FontFaceStyle};

use crate::{TextError, TextFace};

/// Where AureaOS-owned fonts are installed unless explicitly overridden.
const DEFAULT_FONT_ROOT: &str = "/usr/share/fonts/aureaos";

impl TextFace {
    /// Loads a face exclusively from the curated AureaOS font catalog.
    ///
    /// No ambient Fontconfig scan or Fedora font fallback is performed here.
    pub fn system(size: f32, family: Option<&str>) -> Result<Self, TextError> {
        let root = std::env::var_os("AUREA_FONT_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_FONT_ROOT));
        let catalog = FontCatalog::load_curated(&root, CatalogGeneration(1))
            .map_err(|_| TextError::NoSystemFont)?;
        let handle = match family {
            Some(name) => catalog
                .faces()
                .filter(|face| face.family.eq_ignore_ascii_case(name))
                .filter(|face| face.style == FontFaceStyle::Normal)
                .min_by_key(|face| (face.weight.0.abs_diff(400), face.id))
                .and_then(|face| catalog.face(face.id)),
            None => catalog.primary_face(),
        }
        .ok_or(TextError::NoSystemFont)?;
        Self::from_bytes(handle.font_data().to_vec(), handle.info().face_index, size)
    }
}
