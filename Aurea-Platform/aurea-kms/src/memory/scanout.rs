// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! GBM allocation and DRM framebuffer registration for scanout resources.

use std::{
    error::Error,
    fmt,
    os::fd::{AsFd, OwnedFd},
};

use aurea_drm::DrmDeviceIdentity;
use gbm::{BufferObject, BufferObjectFlags, Format, Modifier};

use crate::{
    device::LinuxDrmDevice,
    memory::{
        GbmDeviceManager, GbmDeviceManagerError, KmsFramebufferAllocationMetadata,
        KmsOwnedPlanarFramebuffer, KmsPlanarFramebuffer,
    },
};

/// Explicit choice between the legacy implicit layout and one exact modifier
/// returned by the KMS/GBM compatibility intersection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsScanoutLayout {
    Implicit,
    Modifier(Modifier),
}

/// Failure while preparing a GBM-backed scanout framebuffer.
#[derive(Debug)]
pub enum KmsScanoutFramebufferError {
    DeviceIdentityMismatch {
        expected: DrmDeviceIdentity,
        actual: DrmDeviceIdentity,
    },
    Allocation(GbmDeviceManagerError),
    FramebufferRegistration(String),
    DescriptorClone(String),
    IncompatibleLayout {
        plane: aurea_drm::DrmPlaneId,
    },
    CompatibilityDeviceMismatch {
        expected: DrmDeviceIdentity,
        actual: DrmDeviceIdentity,
    },
}

impl fmt::Display for KmsScanoutFramebufferError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeviceIdentityMismatch { expected, actual } => write!(
                formatter,
                "GBM/DRM device identity mismatch: expected {expected}, got {actual}"
            ),
            Self::Allocation(error) => write!(formatter, "GBM allocation failed: {error}"),
            Self::CompatibilityDeviceMismatch { expected, actual } => write!(
                formatter,
                "Scanout compatibility belongs to DRM device {actual}, allocator owns {expected}"
            ),
            Self::IncompatibleLayout { plane } => write!(
                formatter,
                "Requested allocation layout is not compatible with DRM plane {}",
                plane.raw()
            ),
            Self::DescriptorClone(message) => {
                write!(formatter, "DRM descriptor duplication failed: {message}")
            }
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
        let use_modifiers = !matches!(
            backing
                .modifier()
                .unwrap_or(drm::buffer::DrmModifier::Invalid),
            drm::buffer::DrmModifier::Invalid
        );
        KmsPlanarFramebuffer::create(self.drm, backing, use_modifiers)
            .map_err(KmsScanoutFramebufferError::FramebufferRegistration)
    }

    /// Allocates an owned framebuffer using a previously computed exact
    /// KMS/GBM compatibility result. The layout must be explicitly present
    /// in that result; this method never falls back between layouts.
    pub fn allocate_owned_compatible(
        &self,
        width: u32,
        height: u32,
        compatibility: &super::GbmScanoutCompatibility,
        layout: KmsScanoutLayout,
        usage: BufferObjectFlags,
    ) -> Result<KmsOwnedGbmScanoutFramebuffer, KmsScanoutFramebufferError> {
        if compatibility.device() != self.identity {
            return Err(KmsScanoutFramebufferError::CompatibilityDeviceMismatch {
                expected: self.identity,
                actual: compatibility.device(),
            });
        }
        if !usage.contains(BufferObjectFlags::SCANOUT) {
            return Err(KmsScanoutFramebufferError::Allocation(
                GbmDeviceManagerError::MissingScanoutUsage,
            ));
        }

        match layout {
            KmsScanoutLayout::Implicit if compatibility.implicit_supported() => {
                self.allocate_owned_implicit(width, height, compatibility.format(), usage)
            }
            KmsScanoutLayout::Modifier(modifier)
                if compatibility.explicit_modifiers().contains(&modifier) =>
            {
                self.allocate_owned_with_modifiers(
                    width,
                    height,
                    compatibility.format(),
                    [modifier],
                    usage,
                )
            }
            KmsScanoutLayout::Implicit | KmsScanoutLayout::Modifier(_) => {
                Err(KmsScanoutFramebufferError::IncompatibleLayout {
                    plane: compatibility.plane_id(),
                })
            }
        }
    }

    /// Allocates and registers a framebuffer with its own duplicate of the
    /// already admitted DRM descriptor. The returned guard has no borrow of
    /// this allocator or its Desktop owner.
    pub fn allocate_owned_implicit(
        &self,
        width: u32,
        height: u32,
        format: Format,
        usage: BufferObjectFlags,
    ) -> Result<KmsOwnedGbmScanoutFramebuffer, KmsScanoutFramebufferError> {
        let backing = self
            .gbm
            .allocate_buffer_object::<()>(self.identity, width, height, format, usage)
            .map_err(KmsScanoutFramebufferError::Allocation)?;
        let device = self
            .drm
            .try_clone_owned()
            .map_err(|error| KmsScanoutFramebufferError::DescriptorClone(error.to_string()))?;
        let allocation = KmsFramebufferAllocationMetadata::new(
            width,
            height,
            format,
            backing
                .modifier()
                .unwrap_or(drm::buffer::DrmModifier::Invalid),
        )
        .ok_or_else(|| {
            KmsScanoutFramebufferError::FramebufferRegistration(
                "GBM allocation metadata contains zero dimensions".into(),
            )
        })?;
        KmsOwnedPlanarFramebuffer::create(device, backing, false, allocation)
            .map_err(KmsScanoutFramebufferError::FramebufferRegistration)
    }

    /// Modifier-aware counterpart of allocate_owned_implicit.
    pub fn allocate_owned_with_modifiers(
        &self,
        width: u32,
        height: u32,
        format: Format,
        modifiers: impl IntoIterator<Item = Modifier>,
        usage: BufferObjectFlags,
    ) -> Result<KmsOwnedGbmScanoutFramebuffer, KmsScanoutFramebufferError> {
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
        let use_modifiers = !matches!(
            backing
                .modifier()
                .unwrap_or(drm::buffer::DrmModifier::Invalid),
            drm::buffer::DrmModifier::Invalid
        );
        let device = self
            .drm
            .try_clone_owned()
            .map_err(|error| KmsScanoutFramebufferError::DescriptorClone(error.to_string()))?;
        let allocation = KmsFramebufferAllocationMetadata::new(
            width,
            height,
            format,
            backing
                .modifier()
                .unwrap_or(drm::buffer::DrmModifier::Invalid),
        )
        .ok_or_else(|| {
            KmsScanoutFramebufferError::FramebufferRegistration(
                "GBM allocation metadata contains zero dimensions".into(),
            )
        })?;
        KmsOwnedPlanarFramebuffer::create(device, backing, use_modifiers, allocation)
            .map_err(KmsScanoutFramebufferError::FramebufferRegistration)
    }
}

/// Concrete GBM-backed scanout guard tied to a session-backed DRM device.
///
/// This alias keeps the GBM implementation detail inside aurea-kms so
/// downstream domains do not need a direct GBM dependency.
pub type KmsGbmScanoutFramebuffer<'device, F: AsFd> =
    KmsPlanarFramebuffer<'device, LinuxDrmDevice<F>, BufferObject<()>>;

/// Owned GBM-backed framebuffer; the guard retains its own Session-derived DRM descriptor.
pub type KmsOwnedGbmScanoutFramebuffer =
    KmsOwnedPlanarFramebuffer<LinuxDrmDevice<OwnedFd>, BufferObject<()>>;
