// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Compatibility path for the compositor's DRM inventory.
//!
//! The implementation and ownership live in the backend-independent
//! `aurea-drm` service. Keep this module as a re-export while call sites
//! migrate to importing the service directly.

pub use aurea_drm::{DrmDeviceInfo, DrmDeviceRegistry, DrmDeviceRegistryError};
