// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Font Catalog Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! Builds bounded immutable renderer-neutral snapshots from the session API.

use std::sync::Arc;

use aurea_desktop_api::fonts::{
    FontCatalogError, FontCatalogGeneration, FontCatalogProvider, FontFaceId as ApiFaceId,
    FontStyle,
};
use aurea_font_services::{
    CatalogGeneration, FontCatalog, FontCatalogBuilder, FontEmojiSupport, FontFaceId,
    FontFaceInfo, FontFaceStyle, FontVariationAxis, FontWeight,
};

/// One complete catalog generation received through the shared session client.
pub struct FontCatalogSnapshot {
    generation: FontCatalogGeneration,
    primary_face: ApiFaceId,
    catalog: Arc<FontCatalog>,
}

impl FontCatalogSnapshot {
    /// Enumerates and opens every face within fixed page, face and byte budgets.
    /// No filesystem paths or distribution font discovery are involved.
    pub fn load(provider: &dyn FontCatalogProvider) -> Result<Self, FontCatalogError> {
        let (generation, primary_face) = provider.primary_face()?;
        let mut page = provider.list_faces(Some(generation), None, 64)?;
        if page.generation != generation {
            return Err(FontCatalogError::StaleGeneration);
        }

        let mut builder = FontCatalogBuilder::new(CatalogGeneration(generation.0));
        let mut cursor = page.next_cursor.clone();
        let mut page_count = 0usize;
        let mut face_count = 0usize;

        loop {
            page_count = page_count.saturating_add(1);
            if page_count > 8 || page.faces.len() > 64 {
                return Err(FontCatalogError::ResourceLimit);
            }
            for descriptor in page.faces {
                if descriptor.id.0 == 0 {
                    return Err(FontCatalogError::InvalidRequest);
                }
                let data = provider.open_face(generation, descriptor.id)?;
                if data.generation != generation
                    || data.face_id != descriptor.id
                    || data.face_index != descriptor.face_index
                {
                    return Err(FontCatalogError::StaleGeneration);
                }
                let info = FontFaceInfo {
                    id: FontFaceId(descriptor.id.0),
                    family: descriptor.family,
                    style_name: descriptor.style_name,
                    style: match descriptor.style {
                        FontStyle::Normal => FontFaceStyle::Normal,
                        FontStyle::Italic => FontFaceStyle::Italic,
                        FontStyle::Oblique => FontFaceStyle::Oblique,
                    },
                    weight: FontWeight(descriptor.weight),
                    emoji_support: match descriptor.emoji_support {
                        aurea_desktop_api::fonts::FontEmojiSupport::Unspecified => FontEmojiSupport::Unspecified,
                        aurea_desktop_api::fonts::FontEmojiSupport::Monochrome => FontEmojiSupport::Monochrome,
                        aurea_desktop_api::fonts::FontEmojiSupport::Color => FontEmojiSupport::Color,
                    },
                    source_id: format!("aureaos-provider-face-{}", descriptor.id.0),
                    // Provenance remains authoritative in the service catalog.
                    upstream_url: None,
                    license_id: None,
                    license_path: None,
                    variation_axes: descriptor.variation_axes.into_iter().map(|axis| {
                        FontVariationAxis {
                            tag: axis.tag,
                            minimum: axis.minimum,
                            default: axis.default,
                            maximum: axis.maximum,
                        }
                    }).collect(),
                    face_index: data.face_index,
                };
                builder
                    .add_face(info, data.bytes, descriptor.id == primary_face)
                    .map_err(|_| FontCatalogError::InvalidRequest)?;
                face_count = face_count.saturating_add(1);
                if face_count > 512 {
                    return Err(FontCatalogError::ResourceLimit);
                }
            }

            if page.done {
                break;
            }
            let next = cursor.take()
                .filter(|value| !value.is_empty())
                .ok_or(FontCatalogError::InvalidRequest)?;
            page = provider.list_faces(Some(generation), Some(&next), 64)?;
            if page.generation != generation || page.next_cursor.as_deref() == Some(next.as_str()) {
                return Err(FontCatalogError::StaleGeneration);
            }
            cursor = page.next_cursor.clone();
        }

        let catalog = builder.build().map_err(|_| FontCatalogError::NotAvailable)?;
        Ok(Self {
            generation,
            primary_face,
            catalog: Arc::new(catalog),
        })
    }

    pub fn generation(&self) -> FontCatalogGeneration {
        self.generation
    }

    pub fn primary_face(&self) -> ApiFaceId {
        self.primary_face
    }

    pub fn catalog(&self) -> Arc<FontCatalog> {
        Arc::clone(&self.catalog)
    }
}
