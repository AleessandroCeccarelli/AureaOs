// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-supplied DRM descriptor integration.

use std::{io, os::fd::{AsFd, BorrowedFd, OwnedFd}};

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
    /// Wraps a descriptor already opened by Aurea Session.
    pub fn from_session_descriptor(descriptor: F, identity: DrmDeviceIdentity) -> Self {
        Self {
            descriptor,
            identity,
        }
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
        Ok(LinuxDrmDevice::from_session_descriptor(descriptor, self.identity))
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
