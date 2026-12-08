// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Process-wide, immutable font set for compositor-owned UI labels.
//!
//! Font loading is kept out of the per-label rasterization path. The current
//! set provides a primary UI face plus monochrome symbol and math fallbacks.
//! It is deliberately not advertised as a shaping engine or a CJK solution.

use std::{fs, path::Path};

use fontdue::{Font, FontSettings};

const FONT_PATHS: [&str; 3] = [
    "/usr/share/fonts/aureaos/noto-sans/NotoSans-Variable.ttf",
    "/usr/share/fonts/aureaos/noto-sans-symbols-2/NotoSansSymbols2-Regular.ttf",
    "/usr/share/fonts/aureaos/noto-sans-math/NotoSansMath-Regular.ttf",
];

pub(super) struct FontSet {
    faces: Vec<Font>,
}

impl FontSet {
    fn load() -> Result<Self, String> {
        let faces = FONT_PATHS
            .iter()
            .map(|path| {
                let bytes = fs::read(Path::new(path))
                    .map_err(|error| format!("Unable to read AureaOS font {path}: {error}"))?;
                Font::from_bytes(bytes, FontSettings::default())
                    .map_err(|error| format!("Unable to parse AureaOS font {path}: {error:?}"))
            })
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Self { faces })
    }

    /// Returns the first face containing a real glyph for this character.
    /// Glyph zero is the font's missing-character placeholder and is skipped.
    pub(super) fn face_for(&self, character: char) -> &Font {
        self.faces
            .iter()
            .find(|font| font.lookup_glyph_index(character) != 0)
            .unwrap_or(&self.faces[0])
    }
}

static FONT_SET: std::sync::OnceLock<Result<FontSet, String>> = std::sync::OnceLock::new();

pub(super) fn shared_font_set() -> Result<&'static FontSet, String> {
    FONT_SET
        .get_or_init(FontSet::load)
        .as_ref()
        .map_err(Clone::clone)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_set_has_a_primary_face_and_ordered_fallbacks() {
        assert_eq!(FONT_PATHS.len(), 3);
        assert!(FONT_PATHS[0].contains("noto-sans/NotoSans"));
        assert!(FONT_PATHS[1].contains("noto-sans-symbols-2"));
        assert!(FONT_PATHS[2].contains("noto-sans-math"));
    }
}
