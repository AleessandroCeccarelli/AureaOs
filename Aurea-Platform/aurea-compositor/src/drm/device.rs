// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM device owner with focused lifecycle, native KMS and legacy-boundary modules.

mod error;
mod lifecycle;
mod native;
mod legacy;

use std::path::{Path, PathBuf};

use aurea_session::SessionDevice;
use aurea_kms::DrmDeviceLifecycle;
use smithay::backend::drm::DrmDevice as SmithayDrmDevice;

pub use error::DrmDeviceError;

/// Owns the libseat registration and the isolated transitional Smithay adapter.
pub struct DrmDevice {
    pub(super) device: SmithayDrmDevice,
    pub(super) device_path: PathBuf,
    pub(super) identity: aurea_drm::DrmDeviceIdentity,
    pub(super) session_device: Option<SessionDevice>,
    pub(super) lifecycle: DrmDeviceLifecycle,
}

impl DrmDevice {
    /// Returns the canonical AureaOS identity captured from the kernel device number.
    pub fn identity(&self) -> Result<aurea_drm::DrmDeviceIdentity, DrmDeviceError> {
        Ok(self.identity)
    }

    /// Returns the device path supplied by Udev at acquisition time.
    pub fn device_path(&self) -> &Path {
        &self.device_path
    }
}
