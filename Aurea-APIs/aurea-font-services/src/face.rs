// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Font face identity, variable metadata and immutable face handles.

mod identity;
mod metadata;
mod variation;

pub use identity::{
    CatalogGeneration, FontFaceId, FontFaceIdRegistry, FontFaceIdentityError, FontFaceSourceKey,
};
pub use metadata::{FontFaceHandle, FontFaceInfo};
pub use variation::{
    FontEmojiSupport, FontFaceStyle, FontVariationAxis, FontVariationCoordinate, FontWeight,
};
