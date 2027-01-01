// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{collections::BTreeMap, sync::Arc};

use crate::{
    catalog::{FontCatalog, FontCatalogSource, FontSourceFace},
    error::{FontServiceError, FontServiceResult},
    face::{CatalogGeneration, FontFaceHandle, FontFaceId, FontFaceInfo},
    open_type::read_variation_axes,
};

/// Builder used during bounded service initialization, never in a frame path.
///
/// The same limits apply to repository-managed and platform-discovered faces.
/// A platform adapter may enumerate system and per-user fonts, but it must
/// submit each validated face through this builder rather than bypassing the
/// catalog's resource budget.
#[derive(Debug, Default)]
pub struct FontCatalogBuilder {
    generation: Option<CatalogGeneration>,
    faces: BTreeMap<FontFaceId, FontFaceHandle>,
    primary: Option<FontFaceId>,
    total_bytes: u64,
}

const MAX_CATALOG_FACE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_CATALOG_TOTAL_BYTES: u64 = 192 * 1024 * 1024;
const MAX_CATALOG_FACES: usize = 512;

impl FontCatalogBuilder {
    pub fn new(generation: CatalogGeneration) -> Self {
        Self {
            generation: Some(generation),
            ..Self::default()
        }
    }

    /// Ingests one platform-discovered face and derives variable axes from
    /// its bytes.
    pub fn add_source_face(&mut self, mut face: FontSourceFace) -> FontServiceResult<()> {
        face.info.variation_axes = read_variation_axes(&face.bytes, face.info.face_index)?;
        self.add_face(face.info, face.bytes, face.primary)
    }

    /// Ingests a complete source transactionally before the caller builds
    /// and publishes a snapshot.
    /// On any enumeration or validation error, the existing builder remains unchanged.
    ///
    /// The visitor validates each face immediately, so source implementations
    /// cannot force the service to buffer an unbounded inventory.
    pub fn add_source(&mut self, source: &dyn FontCatalogSource) -> FontServiceResult<usize> {
        let mut staged = Self {
            generation: self.generation,
            faces: self.faces.clone(),
            primary: self.primary,
            total_bytes: self.total_bytes,
        };
        let mut added = 0_usize;
        let reported = source.enumerate_faces(&mut |face| {
            staged.add_source_face(face)?;
            added = added
                .checked_add(1)
                .ok_or(FontServiceError::ResourceLimit)?;
            Ok(())
        })?;
        if reported != added {
            return Err(FontServiceError::InvalidFaceMetadata);
        }
        *self = staged;
        Ok(added)
    }

    pub fn add_face(
        &mut self,
        info: FontFaceInfo,
        bytes: Arc<[u8]>,
        primary: bool,
    ) -> FontServiceResult<()> {
        if info.family.trim().is_empty() || info.source_id.trim().is_empty() {
            return Err(FontServiceError::InvalidFaceMetadata);
        }
        let provenance_fields = [
            info.upstream_url.as_deref(),
            info.license_id.as_deref(),
            info.license_path.as_deref(),
        ];
        let provenance_count = provenance_fields
            .iter()
            .filter(|field| field.is_some())
            .count();
        if provenance_count != 0
            && (provenance_count != provenance_fields.len()
                || !info
                    .upstream_url
                    .as_deref()
                    .is_some_and(|url| url.starts_with("https://"))
                || !info
                    .license_id
                    .as_deref()
                    .is_some_and(|license| !license.trim().is_empty())
                || !info
                    .license_path
                    .as_deref()
                    .is_some_and(|path| !path.trim().is_empty()))
        {
            return Err(FontServiceError::InvalidFaceMetadata);
        }
        if info.variation_axes.iter().any(|axis| !axis.is_valid()) {
            return Err(FontServiceError::InvalidFaceMetadata);
        }
        let mut axis_tags = std::collections::BTreeSet::new();
        if info
            .variation_axes
            .iter()
            .any(|axis| !axis_tags.insert(axis.tag))
        {
            return Err(FontServiceError::InvalidFaceMetadata);
        }
        if bytes.is_empty() {
            return Err(FontServiceError::EmptyFontData);
        }
        let face_bytes =
            u64::try_from(bytes.len()).map_err(|_| FontServiceError::FontFileTooLarge)?;
        if face_bytes > MAX_CATALOG_FACE_BYTES {
            return Err(FontServiceError::FontFileTooLarge);
        }
        if self.faces.len() >= MAX_CATALOG_FACES {
            return Err(FontServiceError::ResourceLimit);
        }
        let total_bytes = self
            .total_bytes
            .checked_add(face_bytes)
            .ok_or(FontServiceError::CatalogBudgetExceeded)?;
        if total_bytes > MAX_CATALOG_TOTAL_BYTES {
            return Err(FontServiceError::CatalogBudgetExceeded);
        }
        if primary && self.primary.is_some() {
            return Err(FontServiceError::MultiplePrimaryFaces);
        }
        if self.faces.contains_key(&info.id) {
            return Err(FontServiceError::DuplicateFaceId);
        }
        if self.faces.values().any(|face| {
            face.info().source_id == info.source_id && face.info().face_index == info.face_index
        }) {
            return Err(FontServiceError::DuplicateSourceFace);
        }
        let id = info.id;
        self.faces.insert(
            id,
            FontFaceHandle {
                info: Arc::new(info),
                bytes,
            },
        );
        if primary {
            self.primary = Some(id);
        }
        self.total_bytes = total_bytes;
        Ok(())
    }

    pub fn build(self) -> FontServiceResult<FontCatalog> {
        let generation = self
            .generation
            .ok_or(FontServiceError::CatalogUnavailable)?;
        if self.faces.is_empty() || self.primary.is_none() {
            return Err(FontServiceError::CatalogUnavailable);
        }
        Ok(FontCatalog {
            generation,
            faces: Arc::new(self.faces),
            primary: self.primary,
        })
    }
}

