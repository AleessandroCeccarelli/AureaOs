// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Text Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-owned access to the canonical AureaOS font catalog.

use std::{
    path::Path,
    sync::{
        Arc,
        mpsc::Receiver,
    },
};

use aurea_desktop_api::fonts::{
    FontCatalogChange, FontCatalogError, FontCatalogGeneration, FontCatalogPage,
    FontCatalogProvider, FontFaceData, FontFaceDescriptor, FontFaceId, FontEmojiSupport as ApiEmojiSupport, FontStyle,
    FontVariationAxis as ApiVariationAxis,
};
use aurea_font_services::{
    CatalogGeneration, FontCatalog, FontCatalogSource, FontCatalogStore, FontServiceResult,
};

/// Shared font capability owned by the active AureaOS session.
///
/// The service publishes immutable catalog generations. Consumers keep
/// snapshots for the duration of their work; a refresh never mutates a
/// catalog that another component is already using.
#[derive(Clone)]
pub struct FontServices {
    catalog: Arc<FontCatalogStore>,
}

impl FontServices {
    /// Loads the repository-managed catalog and creates its single session
    /// publication point. Platform discovery can be added through the same
    /// store without changing consumers or exposing platform types.
    pub fn load_curated(root: &Path) -> FontServiceResult<Self> {
        let catalog = FontCatalog::load_curated(root, CatalogGeneration(1))?;
        Ok(Self::from_catalog(catalog))
    }

    /// Creates the shared service from a fully built initial catalog.
    pub fn from_catalog(catalog: FontCatalog) -> Self {
        Self {
            catalog: Arc::new(FontCatalogStore::new(catalog)),
        }
    }

    /// Acquires the current immutable catalog generation.
    pub fn snapshot(&self) -> FontServiceResult<Arc<FontCatalog>> {
        self.catalog.snapshot()
    }

    /// Rebuilds the complete AureaOS catalog with an optional platform source.
    ///
    /// The source is an adapter input only: curated AureaOS entries retain
    /// their IDs and licensing metadata, while the platform source can add
    /// only faces not already owned by the curated manifest.
    pub fn refresh_with_source(
        &self,
        curated_root: &Path,
        source: &dyn FontCatalogSource,
    ) -> FontServiceResult<CatalogGeneration> {
        self.catalog.refresh_with_source(curated_root, source)
    }
}

impl FontCatalogProvider for FontServices {
    fn primary_face(&self) -> Result<(FontCatalogGeneration, FontFaceId), FontCatalogError> {
        let catalog = self.snapshot().map_err(map_catalog_error)?;
        catalog
            .primary_face()
            .map(|face| (FontCatalogGeneration(catalog.generation().0), FontFaceId(face.info().id.0)))
            .ok_or(FontCatalogError::NotAvailable)
    }

    fn list_faces(
        &self,
        generation: Option<FontCatalogGeneration>,
        cursor: Option<&str>,
        page_size: u16,
    ) -> Result<FontCatalogPage, FontCatalogError> {
        if !(1..=64).contains(&page_size) {
            return Err(FontCatalogError::InvalidRequest);
        }
        let catalog = self.snapshot().map_err(map_catalog_error)?;
        let current = FontCatalogGeneration(catalog.generation().0);
        if generation.is_some_and(|requested| requested != current) {
            return Err(FontCatalogError::StaleGeneration);
        }
        let start = match cursor {
            Some(value) => {
                if value.len() > 32 {
                    return Err(FontCatalogError::InvalidRequest);
                }
                let (cursor_generation, offset) = value
                    .split_once(':')
                    .ok_or(FontCatalogError::InvalidRequest)?;
                if cursor_generation.is_empty()
                    || offset.is_empty()
                    || !cursor_generation.bytes().all(|byte| byte.is_ascii_digit())
                    || !offset.bytes().all(|byte| byte.is_ascii_digit())
                {
                    return Err(FontCatalogError::InvalidRequest);
                }
                let cursor_generation = cursor_generation
                    .parse::<u64>()
                    .map_err(|_| FontCatalogError::InvalidRequest)?;
                if cursor_generation != current.0 {
                    return Err(FontCatalogError::StaleGeneration);
                }
                let offset = offset
                    .parse::<usize>()
                    .map_err(|_| FontCatalogError::InvalidRequest)?;
                if offset == 0 {
                    return Err(FontCatalogError::InvalidRequest);
                }
                offset
            }
            None => 0,
        };
        let face_count = catalog.face_count();
        if cursor.is_some() && start >= face_count {
            return Err(FontCatalogError::InvalidRequest);
        }
        if start > face_count {
            return Err(FontCatalogError::InvalidRequest);
        }

        // The ordered catalog iterator lets a page inspect at most 65 faces:
        // 64 returned records plus one look-ahead to determine completion.
        // Never clone the complete inventory just to serve a bounded page.
        let selected = catalog
            .faces()
            .skip(start)
            .take(usize::from(page_size) + 1)
            .collect::<Vec<_>>();
        let done = selected.len() <= usize::from(page_size);
        let end = start.saturating_add(selected.len().min(usize::from(page_size)));
        let page = selected
            .into_iter()
            .take(usize::from(page_size))
            .map(|face| FontFaceDescriptor {
                id: FontFaceId(face.id.0),
                family: face.family.clone(),
                style_name: face.style_name.clone(),
                style: match face.style {
                    aurea_font_services::FontFaceStyle::Normal => FontStyle::Normal,
                    aurea_font_services::FontFaceStyle::Italic => FontStyle::Italic,
                    aurea_font_services::FontFaceStyle::Oblique => FontStyle::Oblique,
                },
                weight: face.weight.0,
                emoji_support: match face.emoji_support {
                    aurea_font_services::FontEmojiSupport::Unspecified => ApiEmojiSupport::Unspecified,
                    aurea_font_services::FontEmojiSupport::Monochrome => ApiEmojiSupport::Monochrome,
                    aurea_font_services::FontEmojiSupport::Color => ApiEmojiSupport::Color,
                },
                face_index: face.face_index,
                variation_axes: face
                    .variation_axes
                    .iter()
                    .map(|axis| ApiVariationAxis {
                        tag: axis.tag,
                        minimum: axis.minimum,
                        default: axis.default,
                        maximum: axis.maximum,
                    })
                    .collect(),
                upstream_url: face.upstream_url.clone(),
                license_id: face.license_id.clone(),
            })
            .collect();
        Ok(FontCatalogPage {
            generation: current,
            faces: page,
            next_cursor: (!done).then(|| format!("{}:{end}", current.0)),
            done,
        })
    }

    fn open_face(
        &self,
        generation: FontCatalogGeneration,
        face_id: FontFaceId,
    ) -> Result<FontFaceData, FontCatalogError> {
        let catalog = self.snapshot().map_err(map_catalog_error)?;
        if catalog.generation().0 != generation.0 {
            return Err(FontCatalogError::StaleGeneration);
        }
        let id = aurea_font_services::FontFaceId(face_id.0);
        let face = catalog.face(id).ok_or(FontCatalogError::FaceUnavailable)?;
        Ok(FontFaceData {
            generation,
            face_id,
            face_index: face.info().face_index,
            bytes: Arc::from(face.font_data()),
        })
    }

    fn subscribe(&self) -> Receiver<FontCatalogChange> {
        // The catalog store performs the lightweight type mapping at publish
        // time and owns a one-slot queue. No per-consumer bridge thread or
        // unbounded notification backlog is needed.
        self.catalog
            .subscribe_mapped(|generation| FontCatalogChange {
                generation: FontCatalogGeneration(generation.0),
            })
            .unwrap_or_else(|_| {
                let (_sender, receiver) = std::sync::mpsc::sync_channel(1);
                receiver
            })
    }
}

fn map_catalog_error(error: aurea_font_services::FontServiceError) -> FontCatalogError {
    use aurea_font_services::FontServiceError as ServiceError;
    match error {
        ServiceError::FaceUnavailable => FontCatalogError::FaceUnavailable,
        ServiceError::ResourceLimit
        | ServiceError::FontFileTooLarge
        | ServiceError::CatalogBudgetExceeded => FontCatalogError::ResourceLimit,
        ServiceError::CatalogUnavailable | ServiceError::FontSourceUnavailable => {
            FontCatalogError::NotAvailable
        }
        _ => FontCatalogError::InvalidRequest,
    }
}


#[cfg(test)]
#[path = "../tests/unit/fonts_tests.rs"]
mod tests;
