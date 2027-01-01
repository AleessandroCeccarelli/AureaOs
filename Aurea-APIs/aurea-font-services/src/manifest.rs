// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Curated font inventory matching the files installed by the AureaOS Live image.

use crate::face::{FontEmojiSupport, FontFaceId, FontFaceInfo, FontFaceStyle, FontWeight};

/// One font face selected and installed by the AureaOS image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontManifestEntry {
    pub id: FontFaceId,
    pub family: &'static str,
    pub style_name: &'static str,
    pub style: FontFaceStyle,
    pub weight: FontWeight,
    pub relative_path: &'static str,
    /// Canonical upstream project URL for provenance and attribution.
    pub upstream_url: &'static str,
    /// SPDX license identifier for this exact asset.
    pub license_id: &'static str,
    /// Repository-relative path to the retained upstream license notice.
    pub license_path: &'static str,
    /// Index of the face inside a font collection (0 for standalone files).
    pub face_index: u32,
    pub emoji_support: FontEmojiSupport,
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
        upstream_url: "https://github.com/notofonts/latin-greek-cyrillic",
        license_id: "OFL-1.1",
        license_path: "Aurea-Design/fonts/source/google-fonts/noto-sans/OFL.txt",
        face_index: 0,
        emoji_support: FontEmojiSupport::Unspecified,
        primary: true,
    },
    FontManifestEntry {
        id: FontFaceId(2),
        family: "Noto Sans",
        style_name: "Variable Italic",
        style: FontFaceStyle::Italic,
        weight: FontWeight(400),
        relative_path: "noto-sans/NotoSans-Italic-Variable.ttf",
        upstream_url: "https://github.com/notofonts/latin-greek-cyrillic",
        license_id: "OFL-1.1",
        license_path: "Aurea-Design/fonts/source/google-fonts/noto-sans/OFL.txt",
        face_index: 0,
        emoji_support: FontEmojiSupport::Unspecified,
        primary: false,
    },
    FontManifestEntry {
        id: FontFaceId(3),
        family: "Noto Sans Symbols 2",
        style_name: "Regular",
        style: FontFaceStyle::Normal,
        weight: FontWeight(400),
        relative_path: "noto-sans-symbols-2/NotoSansSymbols2-Regular.ttf",
        upstream_url: "https://github.com/notofonts/symbols",
        license_id: "OFL-1.1",
        license_path: "Aurea-Design/fonts/source/google-fonts/noto-sans-symbols-2/OFL.txt",
        face_index: 0,
        emoji_support: FontEmojiSupport::Unspecified,
        primary: false,
    },
    FontManifestEntry {
        id: FontFaceId(4),
        family: "Noto Sans Math",
        style_name: "Regular",
        style: FontFaceStyle::Normal,
        weight: FontWeight(400),
        relative_path: "noto-sans-math/NotoSansMath-Regular.ttf",
        upstream_url: "https://github.com/notofonts/math",
        license_id: "OFL-1.1",
        license_path: "Aurea-Design/fonts/source/google-fonts/noto-sans-math/OFL.txt",
        face_index: 0,
        emoji_support: FontEmojiSupport::Unspecified,
        primary: false,
    },
    FontManifestEntry {
        id: FontFaceId(5),
        family: "Noto Color Emoji",
        style_name: "Color",
        style: FontFaceStyle::Normal,
        weight: FontWeight(400),
        relative_path: "noto-color-emoji/NotoColorEmoji.ttf",
        upstream_url: "https://fonts.google.com/noto/specimen/Noto+Color+Emoji",
        license_id: "OFL-1.1",
        license_path: "Aurea-Design/fonts/source/google-fonts/noto-color-emoji/LICENSE",
        face_index: 0,
        emoji_support: FontEmojiSupport::Color,
        primary: false,
    },
    FontManifestEntry {
        id: FontFaceId(6),
        family: "Source Code Pro",
        style_name: "Regular",
        style: FontFaceStyle::Normal,
        weight: FontWeight(400),
        relative_path: "source-code-pro/SourceCodePro-Regular.ttf",
        upstream_url: "https://github.com/adobe-fonts/source-code-pro",
        license_id: "OFL-1.1",
        license_path: "Aurea-Design/fonts/source/adobe/source-code-pro/LICENSE.md",
        face_index: 0,
        emoji_support: FontEmojiSupport::Unspecified,
        primary: false,
    },
    FontManifestEntry {
        id: FontFaceId(7),
        family: "Source Code Pro",
        style_name: "Bold",
        style: FontFaceStyle::Normal,
        weight: FontWeight(700),
        relative_path: "source-code-pro/SourceCodePro-Bold.ttf",
        upstream_url: "https://github.com/adobe-fonts/source-code-pro",
        license_id: "OFL-1.1",
        license_path: "Aurea-Design/fonts/source/adobe/source-code-pro/LICENSE.md",
        face_index: 0,
        emoji_support: FontEmojiSupport::Unspecified,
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
            emoji_support: self.emoji_support,
            source_id: self.relative_path.to_owned(),
            upstream_url: Some(self.upstream_url.to_owned()),
            license_id: Some(self.license_id.to_owned()),
            license_path: Some(self.license_path.to_owned()),
            variation_axes: Vec::new(),
            face_index: self.face_index,
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/manifest_tests.rs"]
mod tests;
