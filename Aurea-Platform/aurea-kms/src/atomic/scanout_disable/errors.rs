// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Error types for physical scanout disable preparation and validation.

use super::super::validation::{KmsCrtcStateChangeError, KmsPlaneStateChangeError};
use aurea_drm::DrmDeviceIdentity;

/// Failure while converting a prepared disable plan into a TEST_ONLY-validated request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KmsScanoutDisableValidationError {
    DeviceIdentityMismatch {
        expected: DrmDeviceIdentity,
        actual: DrmDeviceIdentity,
    },
    RequestBuild(crate::DrmAtomicBuildError),
    KernelTestOnly(String),
    CrtcState(KmsCrtcStateChangeError),
    PlaneState(KmsPlaneStateChangeError),
    NonZeroConnectorTarget {
        connector_id: u32,
    },
    NonZeroCrtcTarget {
        crtc_id: u32,
    },
    NonZeroPlaneTarget {
        plane_id: u32,
    },
}

impl std::fmt::Display for KmsScanoutDisableValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DeviceIdentityMismatch { expected, actual } => write!(
                f,
                "scanout disable plan belongs to {expected}, not {actual}"
            ),
            Self::RequestBuild(error) => {
                write!(f, "scanout disable request construction failed: {error}")
            }
            Self::KernelTestOnly(error) => {
                write!(f, "DRM TEST_ONLY rejected scanout disable: {error}")
            }
            Self::CrtcState(error) => {
                write!(f, "scanout disable CRTC state validation failed: {error:?}")
            }
            Self::PlaneState(error) => write!(
                f,
                "scanout disable plane state validation failed: {error:?}"
            ),
            Self::NonZeroConnectorTarget { connector_id } => {
                write!(
                    f,
                    "scanout disable request leaves connector {connector_id} attached"
                )
            }
            Self::NonZeroCrtcTarget { crtc_id } => {
                write!(f, "scanout disable request leaves CRTC {crtc_id} active")
            }
            Self::NonZeroPlaneTarget { plane_id } => write!(
                f,
                "scanout disable request leaves plane {plane_id} attached"
            ),
        }
    }
}
impl std::error::Error for KmsScanoutDisableValidationError {}

/// Why a physical scanout disable write set could not be prepared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KmsScanoutDisableBuildError {
    ZeroObjectId(&'static str),
    MissingCrtc(u32),
    DuplicateCrtc(u32),
    DuplicateConnectorState(u32),
    DuplicatePlaneState(u32),
    InvalidCrtcActiveValue { crtc_id: u32, value: u64 },
    ActiveCrtcWithoutMode(u32),
    DanglingConnectorCrtc { connector_id: u32, crtc_id: u64 },
    DanglingPlaneCrtc { plane_id: u32, crtc_id: u64 },
    MissingConnectorHandle(u32),
    UnexpectedConnectorHandle(u32),
    DuplicateConnectorHandle(u32),
    MissingPlaneHandle(u32),
    UnexpectedPlaneHandle(u32),
    DuplicatePlaneHandle(u32),
    MissingProperty { object_id: u32, name: String },
    InvalidPropertyHandle { object_id: u32, name: String },
    Property(String),
    IncompleteConnectorInventory(u32),
    IncompletePlaneInventory(u32),
}

impl std::fmt::Display for KmsScanoutDisableBuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroObjectId(kind) => write!(f, "DRM {kind} has a zero object ID"),
            Self::MissingCrtc(id) => write!(f, "DRM CRTC {id} is absent from the scanout snapshot"),
            Self::DuplicateCrtc(id) => write!(
                f,
                "DRM CRTC {id} appears more than once in the scanout snapshot"
            ),
            Self::DuplicateConnectorState(id) => write!(
                f,
                "DRM connector {id} appears more than once in the scanout snapshot"
            ),
            Self::DuplicatePlaneState(id) => write!(
                f,
                "DRM plane {id} appears more than once in the scanout snapshot"
            ),
            Self::InvalidCrtcActiveValue { crtc_id, value } => {
                write!(f, "DRM CRTC {crtc_id} exposes invalid ACTIVE value {value}")
            }
            Self::ActiveCrtcWithoutMode(id) => write!(f, "active DRM CRTC {id} has no mode blob"),
            Self::DanglingConnectorCrtc {
                connector_id,
                crtc_id,
            } => write!(
                f,
                "DRM connector {connector_id} references unknown CRTC {crtc_id}"
            ),
            Self::DanglingPlaneCrtc { plane_id, crtc_id } => {
                write!(f, "DRM plane {plane_id} references unknown CRTC {crtc_id}")
            }
            Self::MissingConnectorHandle(id) => {
                write!(f, "active connector {id} has no matching typed handle")
            }
            Self::UnexpectedConnectorHandle(id) => {
                write!(f, "connector handle {id} is not bound to the target CRTC")
            }
            Self::DuplicateConnectorHandle(id) => {
                write!(f, "connector handle {id} was supplied more than once")
            }
            Self::MissingPlaneHandle(id) => {
                write!(f, "active plane {id} has no matching typed handle")
            }
            Self::UnexpectedPlaneHandle(id) => {
                write!(f, "plane handle {id} is not bound to the target CRTC")
            }
            Self::DuplicatePlaneHandle(id) => {
                write!(f, "plane handle {id} was supplied more than once")
            }
            Self::MissingProperty { object_id, name } => {
                write!(f, "DRM object {object_id} has no {name} property")
            }
            Self::InvalidPropertyHandle { object_id, name } => {
                write!(f, "DRM object {object_id} has invalid {name} property ID")
            }
            Self::Property(message) => {
                write!(f, "DRM atomic property resolution failed: {message}")
            }
            Self::IncompleteConnectorInventory(id) => {
                write!(f, "connector handle set is incomplete for CRTC {id}")
            }
            Self::IncompletePlaneInventory(id) => {
                write!(f, "plane handle set is incomplete for CRTC {id}")
            }
        }
    }
}
impl std::error::Error for KmsScanoutDisableBuildError {}
