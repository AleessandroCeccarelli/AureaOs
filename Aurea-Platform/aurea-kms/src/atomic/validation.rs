// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! TEST_ONLY validation and immutable validated-request ownership.

use aurea_drm::{DrmFramebufferId, DrmPlaneId};
use drm::control::{
    AtomicCommitFlags, Device as ControlDevice, atomic::AtomicModeReq,
    property::Handle as PropertyHandle,
};

use super::request::AureaAtomicRequest;

/// Asks the kernel to validate an atomic request without applying it.
///
/// TEST_ONLY is always set. ALLOW_MODESET is supplied only when explicitly
/// requested. This function never submits a real commit.
pub fn test_atomic_request<D: ControlDevice>(
    device: &D,
    request: AtomicModeReq,
    allow_modeset: bool,
) -> Result<(), String> {
    let flags = if allow_modeset {
        AtomicCommitFlags::TEST_ONLY | AtomicCommitFlags::ALLOW_MODESET
    } else {
        AtomicCommitFlags::TEST_ONLY
    };
    device
        .atomic_commit(flags, request)
        .map_err(|error| error.to_string())
}

/// A validated request does not yet prove that its single scanout framebuffer
/// write matches the framebuffer lifecycle reservation made by presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsAtomicRequestBindingError {
    ScanoutFramebufferWriteCount { actual: usize },
    ScanoutFramebufferIdentityMismatch,
}

/// An atomic request that passed a kernel TEST_ONLY validation.
///
/// The token owns the exact request that was validated. The kernel still
/// revalidates it at commit time because connector state and resources can
/// change between validation and submission.
#[derive(Debug, Clone)]
pub struct ValidatedAtomicRequest {
    canonical: AureaAtomicRequest,
    allow_modeset: bool,
}

impl ValidatedAtomicRequest {
    pub const fn allows_modeset(&self) -> bool {
        self.allow_modeset
    }

    /// Returns the exact canonical property writes that passed TEST_ONLY.
    pub fn canonical_request(&self) -> &AureaAtomicRequest {
        &self.canonical
    }

    /// Proves that this request contains exactly one FB_ID write and that it
    /// targets the selected plane and framebuffer tracked by presentation.
    /// A single-output page-flip token cannot safely represent a request that
    /// changes multiple planes' framebuffer bindings.
    pub fn validate_single_scanout_binding(
        &self,
        plane: DrmPlaneId,
        framebuffer_property: PropertyHandle,
        framebuffer: DrmFramebufferId,
    ) -> Result<(), KmsAtomicRequestBindingError> {
        let writes = self.canonical.writes();
        let write_count = writes
            .iter()
            .filter(|write| write.property() == framebuffer_property)
            .count();
        if write_count != 1 {
            return Err(KmsAtomicRequestBindingError::ScanoutFramebufferWriteCount {
                actual: write_count,
            });
        }
        let write = writes
            .iter()
            .find(|write| write.property() == framebuffer_property)
            .ok_or(KmsAtomicRequestBindingError::ScanoutFramebufferWriteCount {
                actual: 0,
            })?;
        if u32::from(write.object_id()) != plane.raw()
            || u64::from(write.value()) != u64::from(framebuffer.raw())
        {
            return Err(KmsAtomicRequestBindingError::ScanoutFramebufferIdentityMismatch);
        }
        Ok(())
    }
}

/// Validates an atomic request and retains it for a subsequent commit.
pub fn validate_atomic_request<D: ControlDevice>(
    device: &D,
    request: &AureaAtomicRequest,
    allow_modeset: bool,
) -> Result<ValidatedAtomicRequest, String> {
    let flags = if allow_modeset {
        AtomicCommitFlags::TEST_ONLY | AtomicCommitFlags::ALLOW_MODESET
    } else {
        AtomicCommitFlags::TEST_ONLY
    };
    device
        .atomic_commit(flags, request.to_drm_request())
        .map_err(|error| error.to_string())?;
    Ok(ValidatedAtomicRequest {
        canonical: request.clone(),
        allow_modeset,
    })
}
