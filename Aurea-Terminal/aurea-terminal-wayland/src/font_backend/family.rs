// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal font backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Choice of the primary monospace family and its fallback faces.
//!
//! Production selection consumes the shared curated catalog. The filesystem
//! candidate path remains available only for explicit developer directories.

use std::collections::BTreeMap;

use aurea_font_services::{FontCatalog, FontFaceHandle, FontFaceId, FontFaceStyle};

use super::discovery::FontCandidate;
use super::error::FontBackendError;
use super::face::Face;

/// Families tried, in order, when the caller does not request one.
pub(super) const PREFERRED_FAMILIES: &[&str] = &[
    "Source Code Pro",
    "JetBrains Mono",
    "Fira Code",
    "Cascadia Mono",
    "Noto Sans Mono",
    "DejaVu Sans Mono",
    "Liberation Mono",
    "Ubuntu Mono",
];

/// Maximum number of fallback faces kept in memory.
pub(super) const MAX_FALLBACK_FACES: usize = 6;

/// Pure result of choosing faces from the installed set.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct FamilySelection {
    pub regular: FontCandidate,
    pub bold: Option<FontCandidate>,
    pub italic: Option<FontCandidate>,
    pub bold_italic: Option<FontCandidate>,
    pub fallbacks: Vec<FontCandidate>,
}

pub(super) fn select(
    candidates: &[FontCandidate],
    requested: Option<&str>,
) -> Result<FamilySelection, FontBackendError> {
    let family = choose_family(candidates, requested).ok_or(FontBackendError::NoMonospaceFont)?;
    let in_family = |bold: bool, italic: bool| {
        candidates
            .iter()
            .find(|candidate| {
                candidate.family == family && candidate.bold == bold && candidate.italic == italic
            })
            .cloned()
    };
    let regular = in_family(false, false).ok_or(FontBackendError::NoMonospaceFont)?;
    Ok(FamilySelection {
        regular,
        bold: in_family(true, false),
        italic: in_family(false, true),
        bold_italic: in_family(true, true),
        fallbacks: choose_fallbacks(candidates, &family),
    })
}

fn choose_family(candidates: &[FontCandidate], requested: Option<&str>) -> Option<String> {
    let usable = |name: &str| {
        candidates.iter().any(|candidate| {
            candidate.family.eq_ignore_ascii_case(name)
                && !candidate.bold
                && !candidate.italic
                && candidate.monospace
        })
    };
    let canonical = |name: &str| {
        candidates
            .iter()
            .find(|candidate| candidate.family.eq_ignore_ascii_case(name))
            .map(|candidate| candidate.family.clone())
    };
    if let Some(name) = requested
        && usable(name)
    {
        return canonical(name);
    }
    for name in PREFERRED_FAMILIES {
        if usable(name) {
            return canonical(name);
        }
    }
    candidates
        .iter()
        .find(|candidate| candidate.monospace && !candidate.bold && !candidate.italic)
        .map(|candidate| candidate.family.clone())
}

fn choose_fallbacks(candidates: &[FontCandidate], primary: &str) -> Vec<FontCandidate> {
    let mut chosen: Vec<FontCandidate> = Vec::new();
    let mut push = |candidate: &FontCandidate| {
        if chosen.len() < MAX_FALLBACK_FACES
            && candidate.family != primary
            && !chosen
                .iter()
                .any(|existing| existing.family == candidate.family)
        {
            chosen.push(candidate.clone());
        }
    };
    let regular = |candidate: &&FontCandidate| !candidate.bold && !candidate.italic;
    for candidate in candidates.iter().filter(regular) {
        if candidate.family.contains("Symbols") || candidate.family.contains("Emoji") {
            push(candidate);
        }
    }
    for name in PREFERRED_FAMILIES {
        if let Some(candidate) = candidates
            .iter()
            .filter(regular)
            .find(|candidate| candidate.family == *name)
        {
            push(candidate);
        }
    }
    for candidate in candidates.iter().filter(regular) {
        if candidate.family == "DejaVu Sans" {
            push(candidate);
        }
    }
    chosen
}

/// How a requested style maps onto an available face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct FaceChoice {
    pub face: usize,
    pub synthetic_bold: bool,
    pub synthetic_italic: bool,
}

/// Loaded faces: indices 0..=3 are the style slots of the primary family
/// (regular, bold, italic, bold-italic; missing styles reuse regular).
pub(super) struct FontFamily {
    faces: Vec<Face>,
    style_slots: [Option<usize>; 4],
    fallback_start: usize,
    catalog_face_indices: BTreeMap<FontFaceId, usize>,
}

impl FontFamily {
    /// Build the production Terminal family from the shared immutable catalog.
    ///
    /// The catalog currently ships Source Code Pro regular/bold and the Noto
    /// symbol, emoji, math and proportional faces. Missing italic styles are
    /// synthesized by the existing Swash rasterizer; no file paths are scanned.
    pub(super) fn from_catalog(
        catalog: &FontCatalog,
        requested: Option<&str>,
    ) -> Result<Self, FontBackendError> {
        let handles: Vec<FontFaceHandle> = catalog
            .faces()
            .filter_map(|info| catalog.face(info.id))
            .collect();

        let is_monospace = |handle: &FontFaceHandle| {
            skrifa::FontRef::from_index(handle.font_data(), handle.info().face_index)
                .is_ok_and(|font| {
                    font.metrics(
                        skrifa::instance::Size::unscaled(),
                        skrifa::instance::LocationRef::default(),
                    )
                    .is_monospace
                })
        };
        let regular = |family: &str| {
            handles.iter().find(|handle| {
                handle.info().family.eq_ignore_ascii_case(family)
                    && handle.info().style == FontFaceStyle::Normal
                    && handle.info().weight.0 < 600
                    && is_monospace(handle)
            })
        };

        let selected = requested
            .and_then(regular)
            .or_else(|| PREFERRED_FAMILIES.iter().find_map(|name| regular(name)))
            .cloned()
            .ok_or(FontBackendError::NoMonospaceFont)?;
        let primary_name = selected.info().family.clone();

        let mut faces = vec![Face::from_bytes(
            selected.font_data().to_vec(),
            selected.info().face_index,
        )?];
        let mut catalog_face_indices = BTreeMap::new();
        catalog_face_indices.insert(selected.info().id, 0);
        let mut style_slots = [Some(0), None, None, None];

        let style_requests = [
            (FontFaceStyle::Normal, 600u16, 1usize),
            (FontFaceStyle::Italic, 0u16, 2usize),
            (FontFaceStyle::Italic, 600u16, 3usize),
        ];
        for (style, minimum_weight, slot) in style_requests {
            if let Some(handle) = handles.iter().find(|handle| {
                handle.info().family == primary_name
                    && handle.info().style == style
                    && if minimum_weight == 0 {
                        handle.info().weight.0 < 600
                    } else {
                        handle.info().weight.0 >= minimum_weight
                    }
            }) && let Ok(face) = Face::from_bytes(
                handle.font_data().to_vec(),
                handle.info().face_index,
            ) {
                faces.push(face);
                let index = faces.len() - 1;
                catalog_face_indices.insert(handle.info().id, index);
                style_slots[slot] = Some(index);
            }
        }

        // Stable catalog fallback order: symbols, emoji, math, then general
        // proportional text. One regular face per family, bounded as before.
        const FALLBACK_FAMILIES: &[&str] = &[
            "Noto Sans Symbols 2",
            "Noto Color Emoji",
            "Noto Sans Math",
            "Noto Sans",
        ];
        let fallback_start = faces.len();
        for family in FALLBACK_FAMILIES {
            if *family == primary_name {
                continue;
            }
            if let Some(handle) = handles.iter().find(|handle| {
                handle.info().family == *family
                    && handle.info().style == FontFaceStyle::Normal
                    && handle.info().weight.0 < 600
            }) && let Ok(face) = Face::from_bytes(
                handle.font_data().to_vec(),
                handle.info().face_index,
            ) {
                faces.push(face);
                catalog_face_indices.insert(handle.info().id, faces.len() - 1);
            }

            // The curated Noto Sans italic face is a distinct catalog entry.
            // Load it too: shared fallback selection can legitimately choose
            // it, and every selectable catalog face must have a local index.
            if *family == "Noto Sans"
                && let Some(handle) = handles.iter().find(|handle| {
                    handle.info().family == "Noto Sans"
                        && handle.info().style == FontFaceStyle::Italic
                        && handle.info().weight.0 < 600
                })
                && let Ok(face) = Face::from_bytes(
                    handle.font_data().to_vec(),
                    handle.info().face_index,
                )
            {
                faces.push(face);
                catalog_face_indices.insert(handle.info().id, faces.len() - 1);
            }
        }

        Ok(Self {
            faces,
            style_slots,
            fallback_start,
            catalog_face_indices,
        })
    }

    pub(super) fn load(selection: &FamilySelection) -> Result<Self, FontBackendError> {
        let mut faces = vec![Face::load(
            &selection.regular.path,
            selection.regular.index,
        )?];
        let mut style_slots = [Some(0), None, None, None];
        let styled = [&selection.bold, &selection.italic, &selection.bold_italic];
        for (slot, candidate) in styled.into_iter().enumerate() {
            if let Some(candidate) = candidate
                && let Ok(face) = Face::load(&candidate.path, candidate.index)
            {
                faces.push(face);
                style_slots[slot + 1] = Some(faces.len() - 1);
            }
        }
        let fallback_start = faces.len();
        for candidate in &selection.fallbacks {
            if let Ok(face) = Face::load(&candidate.path, candidate.index) {
                faces.push(face);
            }
        }
        Ok(Self {
            faces,
            style_slots,
            fallback_start,
            catalog_face_indices: BTreeMap::new(),
        })
    }

    pub(super) fn face(&self, index: usize) -> Option<&Face> {
        self.faces.get(index)
    }

    pub(super) fn primary(&self) -> &Face {
        &self.faces[0]
    }

    pub(super) fn loaded_index(&self, id: FontFaceId) -> Option<usize> {
        self.catalog_face_indices.get(&id).copied()
    }

    pub(super) fn fallback_indices(&self) -> std::ops::Range<usize> {
        self.fallback_start..self.faces.len()
    }

    pub(super) fn choose(&self, bold: bool, italic: bool) -> FaceChoice {
        let slot = usize::from(bold) + 2 * usize::from(italic);
        if let Some(face) = self.style_slots[slot] {
            return FaceChoice {
                face,
                synthetic_bold: false,
                synthetic_italic: false,
            };
        }
        let (face, has_bold, has_italic) = match (bold, italic) {
            (true, true) => match (self.style_slots[1], self.style_slots[2]) {
                (Some(bold_face), _) => (bold_face, true, false),
                (None, Some(italic_face)) => (italic_face, false, true),
                (None, None) => (0, false, false),
            },
            _ => (0, false, false),
        };
        FaceChoice {
            face,
            synthetic_bold: bold && !has_bold,
            synthetic_italic: italic && !has_italic,
        }
    }
}
