// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native DRM/KMS discovery and device ownership modules.
//!
//! Active output presentation is owned by Smithay's GLES `DrmCompositor`; no
//! AureaOS-specific CPU-upload or custom page-flip backend is registered here.

pub mod connector_identity;
pub mod device;
pub mod device_manager;
pub mod discovery;
pub mod edid;
pub mod edid_hdr;
pub mod gbm;
pub mod hdr_link;
pub mod identity;
pub mod identity_registry;
pub mod output;
pub(crate) mod output_registry;
pub mod outputs;
pub mod plane_formats;
pub mod registry;
pub mod session;
pub(crate) mod smithay_output;
pub mod surfaces;

pub use plane_formats::{
    DrmPlaneFormatError, DrmPrimaryPlaneFormatCapabilities, discover_primary_plane_formats,
};
pub use session::{DrmSession, DrmSessionError};
