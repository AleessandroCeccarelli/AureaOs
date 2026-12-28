// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Data types for physical scanout disable preparation.

use aurea_drm::{DrmCrtcId, DrmDeviceIdentity};
use drm::control::{connector, crtc, plane};

use super::super::request::DrmAtomicPropertyWrite;
use super::super::validation::{KmsCrtcStateBinding, KmsPlaneStateBinding, ValidatedAtomicRequest};

/// Typed connector and plane handles which the caller claims belong to a CRTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsScanoutDisableObjects<'a> {
    pub crtc: crtc::Handle,
    pub connectors: &'a [connector::Handle],
    pub planes: &'a [plane::Handle],
}

/// A fully identity-checked disable write set and prior-state bindings.
///
/// This is preparation only. It has not passed TEST_ONLY and has not been
/// submitted. The caller must retain the descriptor incarnation and generation
/// authority associated with the snapshot.
#[derive(Debug, Clone)]
pub struct KmsScanoutDisablePlan {
    pub(super) device_identity: DrmDeviceIdentity,
    pub(super) device_generation: u64,
    pub(super) writes: Vec<DrmAtomicPropertyWrite>,
    pub(super) crtc_binding: KmsCrtcStateBinding,
    pub(super) plane_bindings: Vec<KmsPlaneStateBinding>,
}

/// A disable request that passed TEST_ONLY and is restricted to the
/// dedicated blocking scanout-disable submission path.
#[derive(Debug)]
pub struct ValidatedScanoutDisableRequest {
    pub(super) device_identity: DrmDeviceIdentity,
    pub(super) device_generation: u64,
    pub(super) request: ValidatedAtomicRequest,
    pub(super) crtc_id: DrmCrtcId,
}

impl ValidatedScanoutDisableRequest {
    /// Physical CRTC whose scanout disable passed TEST_ONLY.
    pub const fn crtc(&self) -> DrmCrtcId {
        self.crtc_id
    }

    pub const fn device_identity(&self) -> DrmDeviceIdentity {
        self.device_identity
    }

    pub const fn device_generation(&self) -> u64 {
        self.device_generation
    }

    /// Canonical writes retained from the exact TEST_ONLY request.
    pub fn writes(&self) -> &[DrmAtomicPropertyWrite] {
        self.request.canonical_request().writes()
    }

    pub(crate) fn validated_request(&self) -> &ValidatedAtomicRequest {
        &self.request
    }
}

impl KmsScanoutDisablePlan {
    pub const fn device_identity(&self) -> DrmDeviceIdentity {
        self.device_identity
    }

    pub const fn device_generation(&self) -> u64 {
        self.device_generation
    }

    /// Returns the immutable canonical writes prepared from the DRM snapshot.
    pub fn writes(&self) -> &[DrmAtomicPropertyWrite] {
        &self.writes
    }

    /// Returns the prior CRTC state used to validate the disable transition.
    pub const fn crtc_binding(&self) -> KmsCrtcStateBinding {
        self.crtc_binding
    }

    /// Returns prior plane bindings used to validate the disable transition.
    pub fn plane_bindings(&self) -> &[KmsPlaneStateBinding] {
        &self.plane_bindings
    }
}
