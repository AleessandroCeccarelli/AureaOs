// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Fontconfig Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Linux font discovery through the host Fontconfig service.
//!
//! Fontconfig owns platform discovery. AureaOS owns face identity, bounded
//! byte ingestion, OpenType validation and catalog publication.

mod discovery;
mod error;
mod fontconfig_refresh;
mod identity_store;
mod source;
mod user_fonts;

pub use discovery::{FontconfigDiscovery, FontconfigFaceDescriptor};
pub use error::FontconfigDiscoveryError;
pub use identity_store::FontIdentityStoreError;
pub use source::{FontconfigCatalogSource, FontconfigInventorySnapshot};
pub use user_fonts::UserFontManager;
