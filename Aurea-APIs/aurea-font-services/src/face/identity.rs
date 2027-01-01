// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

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
