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
    /// Index of the face inside a font collection (0 for standalone files).
    pub face_index: u32,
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
        face_index: 0,
        primary: true,
    },
    FontManifestEntry {
        id: FontFaceId(2),
        family: "Noto Sans",
        style_name: "Variable Italic",
        style: FontFaceStyle::Italic,
        weight: FontWeight(400),
        relative_path: "noto-sans/NotoSans-Italic-Variable.ttf",
        face_index: 0,
        primary: false,
    },
    FontManifestEntry {
        id: FontFaceId(3),
        family: "Noto Sans Symbols 2",
        style_name: "Regular",
        style: FontFaceStyle::Normal,
        weight: FontWeight(400),
        relative_path: "noto-sans-symbols-2/NotoSansSymbols2-Regular.ttf",
        face_index: 0,
        primary: false,
    },
    FontManifestEntry {
        id: FontFaceId(4),
        family: "Noto Sans Math",
        style_name: "Regular",
        style: FontFaceStyle::Normal,
        weight: FontWeight(400),
        relative_path: "noto-sans-math/NotoSansMath-Regular.ttf",
        face_index: 0,
        primary: false,
    },
    FontManifestEntry {
        id: FontFaceId(5),
        family: "Noto Color Emoji",
        style_name: "Color",
        style: FontFaceStyle::Normal,
        weight: FontWeight(400),
        relative_path: "noto-color-emoji/NotoColorEmoji.ttf",
        face_index: 0,
        primary: false,
    },
    FontManifestEntry {
        id: FontFaceId(6),
        family: "Source Code Pro",
        style_name: "Regular",
        style: FontFaceStyle::Normal,
        weight: FontWeight(400),
        relative_path: "source-code-pro/SourceCodePro-Regular.ttf",
        face_index: 0,
        primary: false,
    },
    FontManifestEntry {
        id: FontFaceId(7),
        family: "Source Code Pro",
        style_name: "Bold",
        style: FontFaceStyle::Normal,
        weight: FontWeight(700),
        relative_path: "source-code-pro/SourceCodePro-Bold.ttf",
        face_index: 0,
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
            face_index: self.face_index,
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/manifest_tests.rs"]
mod tests;
