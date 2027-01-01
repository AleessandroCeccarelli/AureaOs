// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{fs, io::Read, path::Path, sync::Arc};

use crate::{
    catalog::{FontCatalog, FontCatalogBuilder, FontCatalogSource},
    error::{FontServiceError, FontServiceResult},
    face::CatalogGeneration,
    manifest::AUREA_FONT_MANIFEST,
    open_type::read_variation_axes,
};

impl FontCatalog {
    /// Loads only the repository-managed font inventory.
    ///
    /// Optional manifest faces are skipped when absent; the primary face is
    /// mandatory. Use `load_with_source` when the platform inventory must be
    /// included in the same immutable snapshot.
    pub fn load_curated(root: &Path, generation: CatalogGeneration) -> FontServiceResult<Self> {
        let mut builder = FontCatalogBuilder::new(generation);
        Self::add_curated_faces(root, &mut builder)?;
        builder.build()
    }

    /// Builds one catalog snapshot from the curated manifest and a platform
    /// source such as Fontconfig.
    ///
    /// Curated faces are inserted first, preserving their manifest IDs and
    /// licensing metadata. The platform source then contributes only
    /// non-curated faces through the same bounded, transactional builder.
    /// Nothing is published until both inputs have completed successfully.
    pub fn load_with_source(
        root: &Path,
        generation: CatalogGeneration,
        source: &dyn FontCatalogSource,
    ) -> FontServiceResult<Self> {
        let mut builder = FontCatalogBuilder::new(generation);
        Self::add_curated_faces(root, &mut builder)?;
        builder.add_source(source)?;
        builder.build()
    }

    fn add_curated_faces(root: &Path, builder: &mut FontCatalogBuilder) -> FontServiceResult<()> {
        const MAX_FACE_BYTES: u64 = 64 * 1024 * 1024;
        const MAX_CATALOG_BYTES: u64 = 192 * 1024 * 1024;
        let mut total_bytes = 0_u64;

        for entry in AUREA_FONT_MANIFEST {
            let path = root.join(entry.relative_path);
            let metadata = match fs::metadata(&path) {
                Ok(metadata) => metadata,
                Err(_) if !entry.primary => continue,
                Err(_) => return Err(FontServiceError::FontSourceUnavailable),
            };
            let size = metadata.len();
            if size == 0 {
                if entry.primary {
                    return Err(FontServiceError::EmptyFontData);
                }
                continue;
            }
            if size > MAX_FACE_BYTES {
                if entry.primary {
                    return Err(FontServiceError::FontFileTooLarge);
                }
                continue;
            }
            total_bytes = total_bytes
                .checked_add(size)
                .ok_or(FontServiceError::CatalogBudgetExceeded)?;
            if total_bytes > MAX_CATALOG_BYTES {
                return Err(FontServiceError::CatalogBudgetExceeded);
            }
            let file = match fs::File::open(&path) {
                Ok(file) => file,
                Err(_) if !entry.primary => continue,
                Err(_) => return Err(FontServiceError::FontSourceUnavailable),
            };
            let mut bounded = file.take(MAX_FACE_BYTES + 1);
            let mut data = Vec::with_capacity(size as usize);
            if bounded.read_to_end(&mut data).is_err() {
                if entry.primary {
                    return Err(FontServiceError::FontSourceUnavailable);
                }
                continue;
            }
            if data.len() as u64 != size || data.len() as u64 > MAX_FACE_BYTES {
                if entry.primary {
                    return Err(FontServiceError::FontSourceUnavailable);
                }
                continue;
            }
            let bytes = Arc::<[u8]>::from(data);
            let mut info = entry.face_info();
            info.variation_axes = match read_variation_axes(&bytes, info.face_index) {
                Ok(axes) => axes,
                Err(_) if !entry.primary => continue,
                Err(error) => return Err(error),
            };
            builder.add_face(info, bytes, entry.primary)?;
        }
        Ok(())
    }

}
