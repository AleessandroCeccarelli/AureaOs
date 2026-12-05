// SPDX-License-Identifier: GPL-3.0-or-later
// AureaOS — Color Management

//! Safe, backend-independent ICC profile inspection and identity.

mod adjustment;
mod configuration;
mod configuration_manager;
mod header;
mod identity;
mod lcms_engine;
mod profile_catalog;
mod storage;
mod transform;

pub use adjustment::{ColorAdjustment, ColorAdjustmentError, RgbMatrix, RgbValues};
pub use configuration::{ColorConfigurationError, ColorConfigurationId, ColorProfileConfiguration};
pub use configuration_manager::ColorConfigurationManager;
pub use header::{IccHeader, IccHeaderError, IccProfileSummary, IccTag};
pub use identity::IccProfileFingerprint;
pub use lcms_engine::LittleCmsTransformEngine;
pub use profile_catalog::IccProfileCatalog;
pub use storage::{IccProfileStore, ProfileStoreError, StoredProfile};
pub use transform::{
    ColorTransformEngine, ColorTransformError, ColorTransformOptions, RenderingIntent,
    transform_rgba_f32,
};

/// Maximum profile payload accepted by Aurea Color.
pub const MAX_PROFILE_SIZE: usize = 16 * 1024 * 1024;

/// Validates the ICC header and tag table, returning safe profile metadata.
pub fn inspect_profile(bytes: &[u8]) -> Result<IccProfileSummary, IccHeaderError> {
    IccHeader::parse(bytes).map(|header| header.summary())
}

/// Computes a content-addressed identity for a validated ICC profile.
pub fn fingerprint_profile(bytes: &[u8]) -> Result<IccProfileFingerprint, IccHeaderError> {
    IccHeader::parse(bytes)?;
    Ok(IccProfileFingerprint::from_bytes(bytes))
}

