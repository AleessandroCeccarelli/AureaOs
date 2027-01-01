// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared, renderer-independent font inventory and fallback contracts.
//!
//! This crate deliberately has no shaping, rasterization, Wayland or toolkit
//! dependency. Backend-specific font objects stay inside renderer adapters.

mod catalog;
mod catalog_store;
mod error;
mod face;
mod face_cache;
mod fallback;
mod manifest;
mod open_type;
mod refresh_coordinator;

pub use catalog::{
    FontCatalog, FontCatalogBuilder, FontCatalogSource, FontFamilyInfo, FontSourceFace,
};
pub use catalog_store::FontCatalogStore;
pub use error::{FontServiceError, FontServiceResult};
pub use face::{
    CatalogGeneration, FontEmojiSupport, FontFaceHandle, FontFaceId, FontFaceIdRegistry,
    FontFaceIdentityError, FontFaceInfo, FontFaceSourceKey, FontFaceStyle, FontVariationAxis,
    FontVariationCoordinate, FontWeight,
};
pub use face_cache::{CachedFontCoverage, FontFaceParser, ParsedFaceCache};
pub use fallback::{
    CoverageStatus, FallbackRequest, FallbackResult, FontCoverageProvider, FontRequest,
    MissingGlyphPolicy, ParsedFontFace,
};
pub use manifest::{AUREA_FONT_MANIFEST, FontManifestEntry};
pub use open_type::read_variation_axes;
pub use refresh_coordinator::{FontCatalogRefreshCoordinator, FontCatalogRefreshTicket};

#[cfg(test)]
#[path = "../tests/unit/catalog_store_tests.rs"]
mod catalog_store_tests;

#[cfg(test)]
#[path = "../tests/unit/refresh_coordinator_tests.rs"]
mod refresh_coordinator_tests;

#[cfg(test)]
#[path = "../tests/unit/open_type_tests.rs"]
mod open_type_tests;
