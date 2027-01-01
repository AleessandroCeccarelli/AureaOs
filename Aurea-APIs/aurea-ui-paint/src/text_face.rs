// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

//! The interface font of the system.

use std::path::PathBuf;

use aurea_font_services::{CatalogGeneration, FontCatalog, FontFaceStyle};

use crate::{TextError, TextFace};

/// Where the AureaOS fonts are installed unless `AUREA_FONT_ROOT` says otherwise.
const DEFAULT_FONT_ROOT: &str = "/usr/share/fonts/aureaos";

impl TextFace {
    /// The system interface font (the primary face of the shared font
    /// catalog), or the regular face of `family` when it is installed.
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
