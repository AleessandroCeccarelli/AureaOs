// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Curated font inventory matching the files installed by the AureaOS Live image.

use crate::face::{FontFaceId, FontFaceInfo, FontFaceStyle, FontWeight};

/// One font face selected and installed by the AureaOS image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontManifestEntry {
    pub id: FontFaceId,
    pub family: &'static str,
    pub style_name: &'static str,
    pub style: FontFaceStyle,
    pub weight: FontWeight,
    pub relative_path: &'static str,
    pub primary: bool,
}

/// Curated, deterministic font order. Paths are relative to
/// `/usr/share/fonts/aureaos`; no ambient font scan is performed.
pub const AUREA_FONT_MANIFEST: &[FontManifestEntry] = &[
    FontManifestEntry {
        id: FontFaceId(1),
        family: "Noto Sans",
        style_name: "Variable",
        style: FontFaceStyle::Normal,
        weight: FontWeight(400),
        relative_path: "noto-sans/NotoSans-Variable.ttf",
        primary: true,
    },
    FontManifestEntry {
        id: FontFaceId(2),
        family: "Noto Sans",
        style_name: "Variable Italic",
        style: FontFaceStyle::Italic,
        weight: FontWeight(400),
        relative_path: "noto-sans/NotoSans-Italic-Variable.ttf",
        primary: false,
    },
    FontManifestEntry {
        id: FontFaceId(3),
        family: "Noto Sans Symbols 2",
        style_name: "Regular",
        style: FontFaceStyle::Normal,
        weight: FontWeight(400),
        relative_path: "noto-sans-symbols-2/NotoSansSymbols2-Regular.ttf",
        primary: false,
    },
    FontManifestEntry {
        id: FontFaceId(4),
        family: "Noto Sans Math",
        style_name: "Regular",
        style: FontFaceStyle::Normal,
        weight: FontWeight(400),
        relative_path: "noto-sans-math/NotoSansMath-Regular.ttf",
        primary: false,
    },
    FontManifestEntry {
        id: FontFaceId(5),
        family: "Noto Color Emoji",
        style_name: "Color",
        style: FontFaceStyle::Normal,
        weight: FontWeight(400),
        relative_path: "noto-color-emoji/NotoColorEmoji.ttf",
        primary: false,
    },
    FontManifestEntry {
        id: FontFaceId(6),
        family: "Source Code Pro",
        style_name: "Regular",
        style: FontFaceStyle::Normal,
        weight: FontWeight(400),
        relative_path: "source-code-pro/SourceCodePro-Regular.ttf",
        primary: false,
    },
    FontManifestEntry {
        id: FontFaceId(7),
        family: "Source Code Pro",
        style_name: "Bold",
        style: FontFaceStyle::Normal,
        weight: FontWeight(700),
        relative_path: "source-code-pro/SourceCodePro-Bold.ttf",
        primary: false,
    },
];

impl FontManifestEntry {
    pub fn face_info(self) -> FontFaceInfo {
        FontFaceInfo {
            id: self.id,
            family: self.family.to_owned(),
            style_name: self.style_name.to_owned(),
            style: self.style,
            weight: self.weight,
            source_id: self.relative_path.to_owned(),
            face_index: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn manifest_has_unique_ids_and_paths() {
        let ids = AUREA_FONT_MANIFEST
            .iter()
            .map(|entry| entry.id)
            .collect::<BTreeSet<_>>();
        let paths = AUREA_FONT_MANIFEST
            .iter()
            .map(|entry| entry.relative_path)
            .collect::<BTreeSet<_>>();
        assert_eq!(ids.len(), AUREA_FONT_MANIFEST.len());
        assert_eq!(paths.len(), AUREA_FONT_MANIFEST.len());
    }

    #[test]
    fn manifest_has_exactly_one_primary_face() {
        assert_eq!(
            AUREA_FONT_MANIFEST
                .iter()
                .filter(|entry| entry.primary)
                .count(),
            1
        );
        assert_eq!(AUREA_FONT_MANIFEST[0].family, "Noto Sans");
    }
}
