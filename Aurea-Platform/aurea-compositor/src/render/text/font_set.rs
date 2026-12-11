// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Process-wide, immutable font set for compositor-owned UI labels.
//!
//! Font discovery/loading is kept out of the per-label rasterization path.
//! Font bytes are retained for Rustybuzz shaping while fontdue provides the
//! glyph rasterizer. The set provides a primary UI face plus symbol and math
//! fallbacks; it is not a complete bidirectional or CJK layout system.
//!
//! #NienteBacchetteMagiche: un font mancante non si materializza per simpatia.

use std::{fs, path::Path, sync::Arc};

use fontdue::{Font, FontSettings};

const FONT_PATHS: [&str; 3] = [
    "/usr/share/fonts/aureaos/noto-sans/NotoSans-Variable.ttf",
    "/usr/share/fonts/aureaos/noto-sans-symbols-2/NotoSansSymbols2-Regular.ttf",
    "/usr/share/fonts/aureaos/noto-sans-math/NotoSansMath-Regular.ttf",
];

pub(super) struct FontFace {
    bytes: Arc<[u8]>,
    rasterizer: Font,
}

pub(super) struct FontSet {
    faces: Vec<FontFace>,
}

impl FontSet {
    fn load_face(path: &str) -> Result<FontFace, String> {
        let bytes = fs::read(Path::new(path))
            .map_err(|error| format!("Unable to read AureaOS font {path}: {error}"))?;
        let rasterizer = Font::from_bytes(bytes.clone(), FontSettings::default())
            .map_err(|error| format!("Unable to parse AureaOS font {path}: {error:?}"))?;

        Ok(FontFace {
            bytes: Arc::from(bytes),
            rasterizer,
        })
    }

    fn load() -> Result<Self, String> {
        let primary_path = FONT_PATHS[0];
        let primary = Self::load_face(primary_path)?;

        // #PrimaLaStabilita: i fallback migliorano la copertura, non devono
        // impedire al desktop di partire se un pacchetto opzionale manca.
        let mut faces = vec![primary];
        for path in FONT_PATHS.iter().skip(1) {
            match Self::load_face(path) {
                Ok(face) => faces.push(face),
                Err(error) => {
                    tracing::warn!(
                        font_path = *path,
                        %error,
                        "Optional AureaOS font fallback unavailable"
                    );
                }
            }
        }

        Ok(Self { faces })
    }

    /// Returns the first face containing every glyph in a grapheme cluster.
    /// Keeping the cluster together lets the shaper position combining marks
    /// with their base character instead of splitting them across fallback faces.
    /// If no face covers the complete cluster, use the primary face's missing
    /// glyph rather than breaking the cluster into visually unrelated pieces.
    pub(super) fn face_index_for_grapheme(&self, grapheme: &str) -> usize {
        self.faces
            .iter()
            .position(|face| {
                grapheme
                    .chars()
                    .all(|character| face.rasterizer.lookup_glyph_index(character) != 0)
            })
            .unwrap_or(0)
    }

    pub(super) fn face(&self, index: usize) -> &FontFace {
        &self.faces[index]
    }

    pub(super) fn len(&self) -> usize {
        self.faces.len()
    }
}

impl FontFace {
    pub(super) fn shaping_face(&self) -> Result<rustybuzz::Face<'_>, String> {
        rustybuzz::Face::from_slice(&self.bytes, 0)
            .ok_or_else(|| "Unable to create OpenType shaping face".to_owned())
    }

    pub(super) fn rasterizer(&self) -> &Font {
        &self.rasterizer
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
