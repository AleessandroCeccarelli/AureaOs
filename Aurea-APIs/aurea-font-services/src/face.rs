// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::Arc;

/// Stable identity assigned by the curated AureaOS font manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FontFaceId(pub u64);

/// Stable identity of one physical font face, independent of display names.
///
/// A collection file may contain several faces, distinguished by face_index.
/// The source identifier must be canonicalized by the platform adapter.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FontFaceSourceKey {
    pub source_id: String,
    pub face_index: u32,
}

impl FontFaceSourceKey {
    pub fn new(source_id: impl Into<String>, face_index: u32) -> Option<Self> {
        let source_id = source_id.into();
        if source_id.trim().is_empty() {
            return None;
        }
        Some(Self {
            source_id,
            face_index,
        })
    }
}

/// In-memory stable ID allocator for platform-discovered faces.
///
/// IDs are monotonic within this registry lifetime and are not derived from
/// enumeration order, family names or randomized hashers. A persistent
/// service must serialize the key-to-ID mapping before claiming stability
/// across process restarts.
#[derive(Debug, Clone)]
pub struct FontFaceIdRegistry {
    by_source: std::collections::BTreeMap<FontFaceSourceKey, FontFaceId>,
    by_id: std::collections::BTreeMap<FontFaceId, FontFaceSourceKey>,
    next_id: u64,
}

impl Default for FontFaceIdRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl FontFaceIdRegistry {
    /// Platform IDs occupy the upper half of the ID space; curated manifest
    /// IDs remain in their existing low-numbered namespace.
    pub const PLATFORM_ID_START: u64 = 1_u64 << 63;

    pub fn new() -> Self {
        Self {
            by_source: std::collections::BTreeMap::new(),
            by_id: std::collections::BTreeMap::new(),
            next_id: Self::PLATFORM_ID_START,
        }
    }

    /// Returns the existing ID for a source face or allocates a new one.
    pub fn resolve(&mut self, key: FontFaceSourceKey) -> Result<FontFaceId, FontFaceIdentityError> {
        if let Some(id) = self.by_source.get(&key) {
            return Ok(*id);
        }
        let id = FontFaceId(self.next_id);
        if self.by_id.contains_key(&id) {
            return Err(FontFaceIdentityError::IdCollision);
        }
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or(FontFaceIdentityError::IdSpaceExhausted)?;
        self.by_source.insert(key.clone(), id);
        self.by_id.insert(id, key);
        Ok(id)
    }

    /// Returns a deterministic snapshot suitable for a versioned persistence
    /// layer. The iterator is ordered by source identity, never discovery order.
    pub fn entries(&self) -> impl Iterator<Item = (&FontFaceSourceKey, FontFaceId)> {
        self.by_source.iter().map(|(key, id)| (key, *id))
    }

    /// Restores a registry snapshot after validating the reserved ID namespace,
    /// unique source keys, unique IDs and allocator overflow.
    pub fn from_entries(
        entries: impl IntoIterator<Item = (FontFaceSourceKey, FontFaceId)>,
    ) -> Result<Self, FontFaceIdentityError> {
        let mut registry = Self::new();
        let mut highest_id = None;

        for (key, id) in entries {
            if key.source_id.trim().is_empty() || id.0 < Self::PLATFORM_ID_START {
                return Err(FontFaceIdentityError::InvalidSnapshot);
            }
            if registry.by_source.contains_key(&key) || registry.by_id.contains_key(&id) {
                return Err(FontFaceIdentityError::InvalidSnapshot);
            }
            highest_id = Some(highest_id.map_or(id.0, |current: u64| current.max(id.0)));
            registry.by_source.insert(key.clone(), id);
            registry.by_id.insert(id, key);
        }

        if let Some(highest) = highest_id {
            registry.next_id = highest
                .checked_add(1)
                .ok_or(FontFaceIdentityError::IdSpaceExhausted)?;
        }
        Ok(registry)
    }

    pub fn len(&self) -> usize {
        self.by_source.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_source.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontFaceIdentityError {
    IdCollision,
    IdSpaceExhausted,
    InvalidSnapshot,
}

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
pub struct FontFaceInfo {
    pub id: FontFaceId,
    pub family: String,
    pub style_name: String,
    pub style: FontFaceStyle,
    pub weight: FontWeight,
    /// Curated emoji presentation role; platform-discovered faces default to Unspecified.
    pub emoji_support: FontEmojiSupport,
    pub source_id: String,
    /// Upstream project URL, when the face is repository-managed.
    pub upstream_url: Option<String>,
    /// SPDX license identifier, when known.
    pub license_id: Option<String>,
    /// Repository-relative retained license notice, when applicable.
    pub license_path: Option<String>,
    /// Validated variation axes; empty until the face parser discovers them.
    pub variation_axes: Vec<FontVariationAxis>,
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
