// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! TEST_ONLY validation and immutable validated-request ownership.

use aurea_drm::{DrmCrtcId, DrmFramebufferId, DrmPlaneId};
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

/// Previously observed mutable CRTC state properties for one exact CRTC.
///
/// Property handles must come from the current descriptor's CRTC property
/// catalog. Values are the values observed before preparing this atomic request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsCrtcStateBinding {
    pub crtc: DrmCrtcId,
    pub mode_id_property: PropertyHandle,
    pub active_property: PropertyHandle,
    pub previous_mode_blob: u64,
    pub previous_active: u64,
}

/// Errors while comparing canonical CRTC state writes with the prior snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsCrtcStateChangeError {
    DuplicateCrtc { crtc_id: u32 },
    DuplicatePropertyBinding { crtc_id: u32 },
    MultipleModeWrites { crtc_id: u32 },
    MultipleActiveWrites { crtc_id: u32 },
}

/// One CRTC whose MODE_ID or ACTIVE value differs from the observed prior state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsCrtcStateChange {
    pub crtc: DrmCrtcId,
    pub previous_mode_blob: u64,
    pub target_mode_blob: u64,
    pub previous_active: u64,
    pub target_active: u64,
}

/// Previously observed mutable scanout bindings for one exact DRM plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsPlaneStateBinding {
    pub plane: DrmPlaneId,
    pub framebuffer_property: PropertyHandle,
    pub crtc_property: PropertyHandle,
    pub previous_framebuffer: u64,
    pub previous_crtc: u64,
}

/// Errors while comparing canonical plane scanout writes with the prior snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsPlaneStateChangeError {
    DuplicatePlane { plane_id: u32 },
    DuplicatePropertyBinding { plane_id: u32 },
    MultipleFramebufferWrites { plane_id: u32 },
    MultipleCrtcWrites { plane_id: u32 },
}

/// One plane whose FB_ID or CRTC_ID differs from the observed prior state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsPlaneStateChange {
    pub plane: DrmPlaneId,
    pub previous_framebuffer: u64,
    pub target_framebuffer: u64,
    pub previous_crtc: u64,
    pub target_crtc: u64,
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

    /// Compares the exact canonical CRTC MODE_ID/ACTIVE writes with a
    /// caller-supplied snapshot from the same DRM descriptor incarnation.
    ///
    /// The result describes CRTC state changes only. It is not a prediction
    /// of kernel page-flip event delivery and must not be used alone as the
    /// expected event set for an atomic transaction.
    pub fn changed_crtc_states(
        &self,
        bindings: &[KmsCrtcStateBinding],
    ) -> Result<Vec<KmsCrtcStateChange>, KmsCrtcStateChangeError> {
        let mut seen_crtcs = std::collections::HashSet::with_capacity(bindings.len());
        let mut changes = Vec::new();

        for binding in bindings {
            if !seen_crtcs.insert(binding.crtc) {
                return Err(KmsCrtcStateChangeError::DuplicateCrtc {
                    crtc_id: binding.crtc.raw(),
                });
            }
            if binding.mode_id_property == binding.active_property {
                return Err(KmsCrtcStateChangeError::DuplicatePropertyBinding {
                    crtc_id: binding.crtc.raw(),
                });
            }

            let writes = self.canonical.writes();
            let crtc_writes = writes.iter().filter(|write| {
                u32::from(write.object_id()) == binding.crtc.raw()
            });
            let mut mode_values = crtc_writes.clone().filter(|write| {
                write.property() == binding.mode_id_property
            });
            let mut active_values = crtc_writes.filter(|write| {
                write.property() == binding.active_property
            });

            let mode_write = mode_values.next();
            if mode_values.next().is_some() {
                return Err(KmsCrtcStateChangeError::MultipleModeWrites {
                    crtc_id: binding.crtc.raw(),
                });
            }
            let active_write = active_values.next();
            if active_values.next().is_some() {
                return Err(KmsCrtcStateChangeError::MultipleActiveWrites {
                    crtc_id: binding.crtc.raw(),
                });
            }

            let target_mode_blob = mode_write
                .map(|write| u64::from(write.value()))
                .unwrap_or(binding.previous_mode_blob);
            let target_active = active_write
                .map(|write| u64::from(write.value()))
                .unwrap_or(binding.previous_active);

            if target_mode_blob != binding.previous_mode_blob
                || target_active != binding.previous_active
            {
                changes.push(KmsCrtcStateChange {
                    crtc: binding.crtc,
                    previous_mode_blob: binding.previous_mode_blob,
                    target_mode_blob,
                    previous_active: binding.previous_active,
                    target_active,
                });
            }
        }

        changes.sort_by_key(|change| change.crtc);
        Ok(changes)
    }

    /// Compares canonical plane FB_ID/CRTC_ID writes with a caller-supplied
    /// snapshot from the same DRM descriptor incarnation.
    ///
    /// Zero target values are preserved: they represent explicit detach
    /// writes, not missing data. This reports scanout binding changes only;
    /// it does not determine page-flip event eligibility or buffer retirement.
    pub fn changed_plane_states(
        &self,
        bindings: &[KmsPlaneStateBinding],
    ) -> Result<Vec<KmsPlaneStateChange>, KmsPlaneStateChangeError> {
        let mut seen_planes = std::collections::HashSet::with_capacity(bindings.len());
        let mut changes = Vec::new();

        for binding in bindings {
            if !seen_planes.insert(binding.plane) {
                return Err(KmsPlaneStateChangeError::DuplicatePlane {
                    plane_id: binding.plane.raw(),
                });
            }
            if binding.framebuffer_property == binding.crtc_property {
                return Err(KmsPlaneStateChangeError::DuplicatePropertyBinding {
                    plane_id: binding.plane.raw(),
                });
            }

            let writes = self.canonical.writes();
            let plane_writes = writes.iter().filter(|write| {
                u32::from(write.object_id()) == binding.plane.raw()
            });
            let mut framebuffer_writes = plane_writes.clone().filter(|write| {
                write.property() == binding.framebuffer_property
            });
            let mut crtc_writes = plane_writes.filter(|write| {
                write.property() == binding.crtc_property
            });

            let framebuffer_write = framebuffer_writes.next();
            if framebuffer_writes.next().is_some() {
                return Err(KmsPlaneStateChangeError::MultipleFramebufferWrites {
                    plane_id: binding.plane.raw(),
                });
            }
            let crtc_write = crtc_writes.next();
            if crtc_writes.next().is_some() {
                return Err(KmsPlaneStateChangeError::MultipleCrtcWrites {
                    plane_id: binding.plane.raw(),
                });
            }

            let target_framebuffer = framebuffer_write
                .map(|write| u64::from(write.value()))
                .unwrap_or(binding.previous_framebuffer);
            let target_crtc = crtc_write
                .map(|write| u64::from(write.value()))
                .unwrap_or(binding.previous_crtc);

            if target_framebuffer != binding.previous_framebuffer
                || target_crtc != binding.previous_crtc
            {
                changes.push(KmsPlaneStateChange {
                    plane: binding.plane,
                    previous_framebuffer: binding.previous_framebuffer,
                    target_framebuffer,
                    previous_crtc: binding.previous_crtc,
                    target_crtc,
                });
            }
        }

        changes.sort_by_key(|change| change.plane);
        Ok(changes)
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
