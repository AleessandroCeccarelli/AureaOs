// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Font Catalog Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared application-side access to the AureaOS FontCatalog1 service.
//!
//! Applications use this provider instead of implementing D-Bus calls,
//! descriptor handling or catalog invalidation listeners themselves.

mod catalog;

pub use catalog::{FontCatalogClient, FontCatalogSnapshot, FontCatalogWatch};

/// Maximum accepted face payload. The service applies its own stricter
/// catalog budgets; the client independently bounds descriptor reads.
pub const MAX_FACE_BYTES: u64 = 32 * 1024 * 1024;
