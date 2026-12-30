// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Text Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-owned access to the canonical AureaOS font catalog.

use std::{path::Path, sync::Arc};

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
