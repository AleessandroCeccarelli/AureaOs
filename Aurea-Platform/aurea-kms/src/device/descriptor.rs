// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-supplied DRM descriptor integration.

use std::{
    io,
    os::fd::{AsFd, BorrowedFd, OwnedFd},
};

use aurea_drm::DrmDeviceIdentity;

/// Direct DRM UAPI view over a descriptor acquired by Aurea Session.
///
/// This type never opens a device node. The caller must obtain the descriptor
/// through Aurea Session and retain the corresponding session registration
/// until every KMS/GBM/EGL consumer has released its descriptor clones.
pub struct LinuxDrmDevice<F> {
    descriptor: F,
    identity: DrmDeviceIdentity,
}

impl<F: AsFd> LinuxDrmDevice<F> {
    /// Wraps a Session descriptor only after deriving and checking its kernel identity.
    pub fn try_from_session_descriptor(
        descriptor: F,
        expected_identity: DrmDeviceIdentity,
    ) -> io::Result<Self> {
        let actual_identity = DrmDeviceIdentity::from_fd(&descriptor)?.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Session descriptor has no non-zero DRM device identity",
            )
        })?;
        if actual_identity != expected_identity {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "Session descriptor identity mismatch: expected {expected_identity}, got {actual_identity}"
                ),
            ));
        }
        Ok(Self {
            descriptor,
            identity: actual_identity,
        })
    }

    /// Returns AureaOS's stable kernel-device identity.
    pub const fn identity(&self) -> DrmDeviceIdentity {
        self.identity
    }

    /// Borrows the descriptor without transferring its ownership.
    pub fn as_fd(&self) -> BorrowedFd<'_> {
        self.descriptor.as_fd()
    }

    /// Duplicates this exact Session-derived descriptor without opening a device node.
    pub fn try_clone_owned(&self) -> io::Result<LinuxDrmDevice<OwnedFd>> {
        let descriptor = self.descriptor.as_fd().try_clone_to_owned()?;
        LinuxDrmDevice::try_from_session_descriptor(descriptor, self.identity)
    }

    /// Returns the descriptor owner for coordinated teardown.
    ///
    /// Callers must release all resources created from the descriptor before
    /// consuming this value and closing the matching Aurea Session registration.
    pub fn into_descriptor(self) -> F {
        self.descriptor
    }
}

impl<F: AsFd> AsFd for LinuxDrmDevice<F> {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.descriptor.as_fd()
    }
}

impl<F: AsFd> drm::Device for LinuxDrmDevice<F> {}
impl<F: AsFd> drm::control::Device for LinuxDrmDevice<F> {}
