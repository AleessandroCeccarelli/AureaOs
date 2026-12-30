// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable TEST_ONLY-validated multi-CRTC scanout-disable request.

use aurea_drm::{DrmCrtcId, DrmDeviceIdentity};

use super::super::request::AureaAtomicRequest;
use super::super::validation::{KmsCrtcStateBinding, KmsPlaneStateBinding, ValidatedAtomicRequest};
use super::batch::KmsConnectorStateBinding;

/// One multi-CRTC request that passed TEST_ONLY as one atomic transaction.
#[derive(Debug)]
pub struct ValidatedScanoutDisableBatchRequest {
    pub(super) device_identity: DrmDeviceIdentity,
    pub(super) device_generation: u64,
    pub(super) request: ValidatedAtomicRequest,
    pub(super) crtc_bindings: Vec<KmsCrtcStateBinding>,
    pub(super) connector_bindings: Vec<KmsConnectorStateBinding>,
    pub(super) plane_bindings: Vec<KmsPlaneStateBinding>,
}

impl ValidatedScanoutDisableBatchRequest {
    pub const fn device_identity(&self) -> DrmDeviceIdentity {
        self.device_identity
    }

    pub const fn device_generation(&self) -> u64 {
        self.device_generation
    }

    pub fn crtcs(&self) -> Vec<DrmCrtcId> {
        self.crtc_bindings
            .iter()
            .map(|binding| binding.crtc)
            .collect()
    }

    pub fn crtc_bindings(&self) -> &[KmsCrtcStateBinding] {
        &self.crtc_bindings
    }

    pub fn connector_bindings(&self) -> &[KmsConnectorStateBinding] {
        &self.connector_bindings
    }

    pub fn plane_bindings(&self) -> &[KmsPlaneStateBinding] {
        &self.plane_bindings
    }

    pub fn writes(&self) -> &[super::super::request::DrmAtomicPropertyWrite] {
        self.request.canonical_request().writes()
    }

    pub(crate) fn validated_request(&self) -> &ValidatedAtomicRequest {
        &self.request
    }

    pub(crate) fn canonical_request(&self) -> &AureaAtomicRequest {
        self.request.canonical_request()
    }
}
