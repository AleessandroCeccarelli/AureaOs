// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! GBM allocation and DRM framebuffer registration for scanout resources.

use std::{error::Error, fmt, os::fd::AsFd};

use aurea_drm::DrmDeviceIdentity;
use gbm::{BufferObject, BufferObjectFlags, Format, Modifier};

use crate::{
    device::LinuxDrmDevice,
    memory::{GbmDeviceManager, GbmDeviceManagerError, KmsPlanarFramebuffer},
};

/// Failure while preparing a GBM-backed scanout framebuffer.
#[derive(Debug)]
pub enum KmsScanoutFramebufferError {
    DeviceIdentityMismatch {
        expected: DrmDeviceIdentity,
        actual: DrmDeviceIdentity,
    },
    Allocation(GbmDeviceManagerError),
    FramebufferRegistration(String),
}

impl fmt::Display for KmsScanoutFramebufferError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeviceIdentityMismatch { expected, actual } => write!(
                formatter,
                "GBM/DRM device identity mismatch: expected {expected}, got {actual}"
            ),
            Self::Allocation(error) => write!(formatter, "GBM allocation failed: {error}"),
            Self::FramebufferRegistration(message) => {
                write!(formatter, "DRM framebuffer registration failed: {message}")
            }
        }
    }
}

impl Error for KmsScanoutFramebufferError {}

/// Binds the existing GBM manager to the session-backed DRM control device.
///
/// This is a short-lived adapter, not another device owner. The returned
/// framebuffer borrows the DRM device and owns its GBM backing allocation.
pub struct KmsScanoutFramebufferAllocator<'device, F: AsFd> {
    identity: DrmDeviceIdentity,
    drm: &'device LinuxDrmDevice<F>,
    gbm: &'device GbmDeviceManager,
}

impl<'device, F: AsFd> KmsScanoutFramebufferAllocator<'device, F> {
    pub fn new(
        identity: DrmDeviceIdentity,
        drm: &'device LinuxDrmDevice<F>,
        gbm: &'device GbmDeviceManager,
    ) -> Result<Self, KmsScanoutFramebufferError> {
        let actual = drm.identity();
        if actual != identity {
            return Err(KmsScanoutFramebufferError::DeviceIdentityMismatch {
                expected: identity,
                actual,
            });
        }
        Ok(Self { identity, drm, gbm })
    }

    /// Allocates a GBM buffer with implicit layout and registers it using
    /// DRM ADDFB2. Format and usage must already be selected from KMS
    /// capabilities by the caller.
    pub fn allocate_implicit(
        &self,
        width: u32,
        height: u32,
        format: Format,
        usage: BufferObjectFlags,
    ) -> Result<
        KmsPlanarFramebuffer<'device, LinuxDrmDevice<F>, BufferObject<()>>,
        KmsScanoutFramebufferError,
    > {
        let backing = self
            .gbm
            .allocate_buffer_object::<()>(self.identity, width, height, format, usage)
            .map_err(KmsScanoutFramebufferError::Allocation)?;
        KmsPlanarFramebuffer::create(self.drm, backing, false)
            .map_err(KmsScanoutFramebufferError::FramebufferRegistration)
    }

    /// Allocates from an explicit modifier candidate set and registers the
    /// resulting allocation using DRM ADDFB2 with modifier metadata.
    pub fn allocate_with_modifiers(
        &self,
        width: u32,
        height: u32,
        format: Format,
        modifiers: impl IntoIterator<Item = Modifier>,
        usage: BufferObjectFlags,
    ) -> Result<
        KmsPlanarFramebuffer<'device, LinuxDrmDevice<F>, BufferObject<()>>,
        KmsScanoutFramebufferError,
    > {
        let backing = self
            .gbm
            .allocate_buffer_object_with_modifiers::<()>(
                self.identity,
                width,
                height,
                format,
                modifiers,
                usage,
            )
            .map_err(KmsScanoutFramebufferError::Allocation)?;
        let use_modifiers = backing
            .modifier()
            .is_some_and(|modifier| !matches!(modifier, drm::buffer::DrmModifier::Invalid));
        KmsPlanarFramebuffer::create(self.drm, backing, use_modifiers)
            .map_err(KmsScanoutFramebufferError::FramebufferRegistration)
    }
}

/// Concrete GBM-backed scanout guard tied to a session-backed DRM device.
///
/// This alias keeps the GBM implementation detail inside aurea-kms so
/// downstream domains do not need a direct GBM dependency.
pub type KmsGbmScanoutFramebuffer<'device, F: AsFd> =
    KmsPlanarFramebuffer<'device, LinuxDrmDevice<F>, BufferObject<()>>;
