// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Fontconfig Backend
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{fs, path::PathBuf};

use aurea_font_services::{FontFaceStyle, FontWeight};
use fontconfig::{
    FC_FAMILY, FC_FILE, FC_FONTFORMAT, FC_FULLNAME, FC_INDEX, FC_POSTSCRIPT_NAME, FC_SLANT,
    FC_SLANT_ITALIC, FC_SLANT_OBLIQUE, FC_SLANT_ROMAN, FC_STYLE, FC_WEIGHT, FC_WEIGHT_BLACK,
    FC_WEIGHT_BOLD, FC_WEIGHT_BOOK, FC_WEIGHT_DEMIBOLD, FC_WEIGHT_EXTRABOLD, FC_WEIGHT_EXTRALIGHT,
    FC_WEIGHT_HEAVY, FC_WEIGHT_LIGHT, FC_WEIGHT_MEDIUM, FC_WEIGHT_NORMAL, FC_WEIGHT_REGULAR,
    FC_WEIGHT_SEMIBOLD, FC_WEIGHT_THIN, Fontconfig, ObjectSet, Pattern,
};

use crate::FontconfigDiscoveryError;

const MAX_FONTCONFIG_RECORDS: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontconfigFaceDescriptor {
    pub family: String,
    pub style_name: String,
    pub full_name: Option<String>,
    pub postscript_name: Option<String>,
    pub font_format: Option<String>,
    pub path: PathBuf,
    pub canonical_path: PathBuf,
    pub face_index: u32,
    pub weight: FontWeight,
    pub style: FontFaceStyle,
}

/// Enumerates Fontconfig-visible faces. This is metadata discovery only.
pub struct FontconfigDiscovery;

impl FontconfigDiscovery {
    pub fn new() -> Self {
        Self
    }

    pub fn discover(&self) -> Result<Vec<FontconfigFaceDescriptor>, FontconfigDiscoveryError> {
        self.discover_from_roots(&[])
    }

    /// Discovers only faces below the supplied canonical roots. Filtering is
    /// performed before the accepted-record limit, so global distro fonts
    /// cannot exhaust the user-font inventory budget.
    pub fn discover_from_roots(
        &self,
        allowed_roots: &[PathBuf],
    ) -> Result<Vec<FontconfigFaceDescriptor>, FontconfigDiscoveryError> {
        let config = Fontconfig::new()?;
        let pattern = Pattern::new(&config)?;
        let mut objects = ObjectSet::new(&config)?;
        for object in [
            FC_FAMILY,
            FC_FILE,
            FC_INDEX,
            FC_STYLE,
            FC_WEIGHT,
            FC_SLANT,
            FC_FULLNAME,
            FC_POSTSCRIPT_NAME,
            FC_FONTFORMAT,
        ] {
            objects.add(object)?;
        }

        // Fontconfig's list API materializes a FontSet. Bound the number of
        // records accepted from that API before opening or retaining font bytes.
        let font_set = fontconfig::list_fonts(&pattern, Some(&objects))?;
        let mut faces = Vec::new();

        for item in font_set.iter() {
            let family = match item.get_string(FC_FAMILY) {
                Ok(value) if !value.trim().is_empty() => value.to_owned(),
                _ => continue,
            };
            let path_text = match item.get_string(FC_FILE) {
                Ok(value) if !value.is_empty() => value,
                _ => continue,
            };
            let path = PathBuf::from(path_text);
            // A stale or inaccessible system-font path must not poison the
            // user-font inventory. Candidates that cannot be canonicalized
            // are skipped before provenance and metadata processing.
            let canonical_path = match fs::canonicalize(&path) {
                Ok(path) => path,
                Err(_) => continue,
            };
            if !allowed_roots.is_empty()
                && !allowed_roots
                    .iter()
                    .any(|root| canonical_path.starts_with(root))
            {
                continue;
            }
            if faces.len() >= MAX_FONTCONFIG_RECORDS {
                return Err(FontconfigDiscoveryError::ResourceLimit);
            }
            let face_index = u32::try_from(item.get_int(FC_INDEX)?)
                .map_err(|_| FontconfigDiscoveryError::InvalidMetadata("face index"))?;

            let style_name = item
                .get_string(FC_STYLE)
                .ok()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or("Regular")
                .to_owned();
            let style = match item.get_int(FC_SLANT).unwrap_or(FC_SLANT_ROMAN) {
                FC_SLANT_ITALIC => FontFaceStyle::Italic,
                FC_SLANT_OBLIQUE => FontFaceStyle::Oblique,
                _ => FontFaceStyle::Normal,
            };
            let weight = match item.get_int(FC_WEIGHT).unwrap_or(FC_WEIGHT_NORMAL) {
                FC_WEIGHT_THIN => 100,
                FC_WEIGHT_EXTRALIGHT | FC_WEIGHT_LIGHT => 300,
                FC_WEIGHT_BOOK => 350,
                FC_WEIGHT_REGULAR | FC_WEIGHT_NORMAL => 400,
                FC_WEIGHT_MEDIUM => 500,
                FC_WEIGHT_DEMIBOLD | FC_WEIGHT_SEMIBOLD => 600,
                FC_WEIGHT_BOLD => 700,
                FC_WEIGHT_EXTRABOLD | FC_WEIGHT_HEAVY => 800,
                FC_WEIGHT_BLACK => 900,
                _ => 400,
            };

            faces.push(FontconfigFaceDescriptor {
                family,
                style_name,
                full_name: item.get_string(FC_FULLNAME).ok().map(str::to_owned),
                postscript_name: item.get_string(FC_POSTSCRIPT_NAME).ok().map(str::to_owned),
                font_format: item.get_string(FC_FONTFORMAT).ok().map(str::to_owned),
                path,
                canonical_path,
                face_index,
                weight: FontWeight(weight),
                style,
            });
        }

        faces.sort_by(|a, b| {
            a.canonical_path
                .cmp(&b.canonical_path)
                .then_with(|| a.face_index.cmp(&b.face_index))
                .then_with(|| a.family.cmp(&b.family))
        });
        faces.dedup_by(|a, b| a.canonical_path == b.canonical_path && a.face_index == b.face_index);
        Ok(faces)
    }
}
