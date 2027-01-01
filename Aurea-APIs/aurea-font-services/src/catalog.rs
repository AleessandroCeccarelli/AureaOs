// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Catalog coordination, loading, source admission and bounded construction.

mod builder;
mod loader;
mod manager;
mod source;

pub use builder::FontCatalogBuilder;
pub use manager::{FontCatalog, FontFamilyInfo};
pub use source::{FontCatalogSource, FontSourceFace};

#[cfg(test)]
#[path = "../tests/unit/catalog_tests.rs"]
mod tests;
