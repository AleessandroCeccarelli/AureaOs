// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal font backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Choice of the primary monospace family and its fallback faces.

use super::discovery::FontCandidate;
use super::error::FontBackendError;
use super::face::Face;

/// Families tried, in order, when the caller does not request one.
pub(super) const PREFERRED_FAMILIES: &[&str] = &[
    // AureaOS managed monospace family first, then common developer fonts.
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
    // Symbols and emoji first: they cover what monospace families usually lack.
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
}

impl FontFamily {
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
            // A broken fallback must not prevent the terminal from starting.
            if let Ok(face) = Face::load(&candidate.path, candidate.index) {
                faces.push(face);
            }
        }
        Ok(Self {
            faces,
            style_slots,
            fallback_start,
        })
    }

    pub(super) fn face(&self, index: usize) -> Option<&Face> {
        self.faces.get(index)
    }

    pub(super) fn primary(&self) -> &Face {
        &self.faces[0]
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
        // Prefer a real bold or italic face over synthesizing both effects.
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
