// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::Arc;

/// Stable identity assigned by the curated AureaOS font manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FontFaceId(pub u64);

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

/// Renderer-independent metadata for one face in the AureaOS catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFaceInfo {
    pub id: FontFaceId,
    pub family: String,
    pub style_name: String,
    pub style: FontFaceStyle,
    pub weight: FontWeight,
    pub source_id: String,
    /// Upstream project URL, when the face is repository-managed.
    pub upstream_url: Option<String>,
    /// SPDX license identifier, when known.
    pub license_id: Option<String>,
    /// Repository-relative retained license notice, when applicable.
    pub license_path: Option<String>,
    pub face_index: u32,
}

/// Immutable font data shared by consumers. Parsing and mutable rasterizer
/// state remain private to the adapter that owns them.
#[derive(Debug, Clone)]
pub struct FontFaceHandle {
    pub(crate) info: Arc<FontFaceInfo>,
    pub(crate) bytes: Arc<[u8]>,
}

impl FontFaceHandle {
    pub fn info(&self) -> &FontFaceInfo {
        &self.info
    }

    /// Returns immutable source bytes for a private backend adapter.
    pub fn font_data(&self) -> &[u8] {
        &self.bytes
    }

    pub fn byte_len(&self) -> usize {
        self.bytes.len()
    }
}
