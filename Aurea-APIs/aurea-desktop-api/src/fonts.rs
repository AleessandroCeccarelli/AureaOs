// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Public, renderer-neutral access to the AureaOS font catalog.
//!
//! Applications consume catalog metadata and immutable face data through this
//! contract. Platform discovery, filesystem paths, Fontconfig and renderer
//! implementation details remain private to AureaOS services and adapters.

use std::sync::{Arc, mpsc::Receiver};

/// Stable catalog generation used to keep paged enumeration and face opens coherent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FontCatalogGeneration(pub u64);

/// Stable identifier for one face, not for its containing font file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FontFaceId(pub u64);

/// Backend-neutral emoji presentation role declared by the AureaOS catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontEmojiSupport {
    Unspecified,
    Monochrome,
    Color,
}

/// Backend-neutral style classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontStyle {
    Normal,
    Italic,
    Oblique,
}

/// OpenType variation axis in signed 16.16 fixed-point units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontVariationAxis {
    pub tag: [u8; 4],
    pub minimum: i32,
    pub default: i32,
    pub maximum: i32,
}

/// Public metadata for one installed face. No host paths or source identifiers
/// are exposed to applications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFaceDescriptor {
    pub id: FontFaceId,
    pub family: String,
    pub style_name: String,
    pub style: FontStyle,
    pub weight: u16,
    pub emoji_support: FontEmojiSupport,
    pub face_index: u32,
    pub variation_axes: Vec<FontVariationAxis>,
    pub upstream_url: Option<String>,
    pub license_id: Option<String>,
}

/// One generation-consistent page of the installed font inventory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontCatalogPage {
    pub generation: FontCatalogGeneration,
    pub faces: Vec<FontFaceDescriptor>,
    pub next_cursor: Option<String>,
    pub done: bool,
}

/// Immutable font bytes opened from a catalog face. The collection index is
/// retained because one font file may contain more than one face.
#[derive(Debug, Clone)]
pub struct FontFaceData {
    pub generation: FontCatalogGeneration,
    pub face_id: FontFaceId,
    pub face_index: u32,
    pub bytes: Arc<[u8]>,
}

/// Bounded catalog request failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontCatalogError {
    InvalidRequest,
    StaleGeneration,
    FaceUnavailable,
    NotAvailable,
    ResourceLimit,
    IncompatibleVersion,
}

/// Lightweight invalidation emitted after a complete catalog generation is published.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontCatalogChange {
    pub generation: FontCatalogGeneration,
}

/// Read-only catalog contract for first-party and third-party applications.
///
/// Implementations must cap page size at 64, keep every page tied to one
/// immutable generation, and reject stale generation/face pairs. Continuation
/// cursors must be bounded and generation-scoped; a cursor from an older
/// generation must return StaleGeneration rather than being applied to the
/// current inventory. subscribe must immediately deliver the current
/// generation before later changes. Implementations must also impose a fixed
/// upper bound on active subscriptions and return a closed receiver when that
/// implementation-specific resource limit has been reached.
pub trait FontCatalogProvider: Send + Sync {
    /// Returns the canonical interface face for this catalog generation.
    fn primary_face(&self) -> Result<(FontCatalogGeneration, FontFaceId), FontCatalogError>;

    fn list_faces(
        &self,
        generation: Option<FontCatalogGeneration>,
        cursor: Option<&str>,
        page_size: u16,
    ) -> Result<FontCatalogPage, FontCatalogError>;

    fn open_face(
        &self,
        generation: FontCatalogGeneration,
        face_id: FontFaceId,
    ) -> Result<FontFaceData, FontCatalogError>;

    fn subscribe(&self) -> Receiver<FontCatalogChange>;
}
