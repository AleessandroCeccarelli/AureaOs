// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

/// Catalog-local generation. A new catalog snapshot receives a new value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CatalogGeneration(pub u64);

/// Normalized style classification independent of any font backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FontFaceStyle {
    Normal,
    Italic,
    Oblique,
}

/// CSS-like numeric weight represented without backend-specific types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FontWeight(pub u16);

/// OpenType variation axis metadata in signed 16.16 fixed-point units.
///
/// The four-byte tag is preserved exactly (for example, `wght`, `wdth`,
/// `slnt` or `opsz`). Values are not inferred from family names: they must
/// come from validated font tables or trusted manifest metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontVariationAxis {
    pub tag: [u8; 4],
    pub minimum: i32,
    pub default: i32,
    pub maximum: i32,
}

impl FontVariationAxis {
    /// Rejects invalid ranges and tags that are not printable ASCII.
    pub fn is_valid(&self) -> bool {
        self.tag.iter().all(|byte| (0x20..=0x7e).contains(byte))
            && self.minimum <= self.default
            && self.default <= self.maximum
    }

    /// Clamps a requested 16.16 coordinate to the supported axis range.
    pub fn clamp(&self, value: i32) -> i32 {
        value.clamp(self.minimum, self.maximum)
    }
}

/// One requested OpenType variation coordinate in signed 16.16 units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FontVariationCoordinate {
    pub tag: [u8; 4],
    pub value: i32,
}

/// Semantic emoji presentation capability declared by the curated face manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FontEmojiSupport {
    /// No curated emoji-specific role is assigned to this face.
    Unspecified,
    /// The face is curated for monochrome emoji presentation.
    Monochrome,
    /// The face is curated for color emoji presentation.
    Color,
}

/// Renderer-independent metadata for one face in the AureaOS catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
