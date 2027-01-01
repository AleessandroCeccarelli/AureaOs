// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::{DrmConnectorId, DrmCrtcId, DrmPlaneId};

/// A physical scanout observation cannot be joined without guessing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrmScanoutTopologyError {
    DeviceMismatch,
    GenerationMismatch,
    DuplicateConnector(DrmConnectorId),
    DuplicateCrtc(DrmCrtcId),
    DuplicatePlane(DrmPlaneId),
    MissingConnectorState(DrmConnectorId),
    MissingCrtcState(DrmCrtcId),
    MissingPlaneState(DrmPlaneId),
    UnexpectedConnectorState(DrmConnectorId),
    UnexpectedCrtcState(DrmCrtcId),
    UnexpectedPlaneState(DrmPlaneId),
    MissingPlaneCapabilities(DrmPlaneId),
    DuplicatePlaneCapabilities(DrmPlaneId),
    UnexpectedPlaneCapabilities(DrmPlaneId),
    MissingCrtcForConnector {
        connector: DrmConnectorId,
        crtc: DrmCrtcId,
    },
    InactiveCrtcForConnector {
        connector: DrmConnectorId,
        crtc: DrmCrtcId,
    },
    MissingCrtcForPlane {
        plane: DrmPlaneId,
        crtc: DrmCrtcId,
    },
    InactiveCrtcForPlane {
        plane: DrmPlaneId,
        crtc: DrmCrtcId,
    },
    PartialPlaneBinding {
        plane: DrmPlaneId,
    },
    InvalidCrtcActiveValue {
        crtc: DrmCrtcId,
        value: u64,
    },
    ActiveCrtcWithoutMode {
        crtc: DrmCrtcId,
    },
}

impl std::fmt::Display for DrmScanoutTopologyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DeviceMismatch => f.write_str("scanout state belongs to another DRM device"),
            Self::GenerationMismatch => {
                f.write_str("scanout state belongs to another device generation")
            }
            Self::DuplicateConnector(id) => {
                write!(f, "duplicate connector {} in scanout inventory", id.raw())
            }
            Self::DuplicateCrtc(id) => {
                write!(f, "duplicate CRTC {} in scanout inventory", id.raw())
            }
            Self::DuplicatePlane(id) => {
                write!(f, "duplicate plane {} in scanout inventory", id.raw())
            }
            Self::MissingConnectorState(id) => {
                write!(f, "connector {} has no captured scanout state", id.raw())
            }
            Self::MissingCrtcState(id) => {
                write!(f, "CRTC {} has no captured scanout state", id.raw())
            }
            Self::MissingPlaneState(id) => {
                write!(f, "plane {} has no captured scanout state", id.raw())
            }
            Self::UnexpectedConnectorState(id) => {
                write!(f, "scanout state contains unknown connector {}", id.raw())
            }
            Self::UnexpectedCrtcState(id) => {
                write!(f, "scanout state contains unknown CRTC {}", id.raw())
            }
            Self::UnexpectedPlaneState(id) => {
                write!(f, "scanout state contains unknown plane {}", id.raw())
            }
            Self::MissingPlaneCapabilities(id) => {
                write!(f, "plane {} has no capability record", id.raw())
            }
            Self::DuplicatePlaneCapabilities(id) => {
                write!(f, "plane {} has duplicate capability records", id.raw())
            }
            Self::UnexpectedPlaneCapabilities(id) => {
                write!(f, "capability record references unknown plane {}", id.raw())
            }
            Self::MissingCrtcForConnector { connector, crtc } => write!(
                f,
                "connector {} references missing CRTC {}",
                connector.raw(),
                crtc.raw()
            ),
            Self::InactiveCrtcForConnector { connector, crtc } => write!(
                f,
                "connector {} references inactive CRTC {}",
                connector.raw(),
                crtc.raw()
            ),
            Self::MissingCrtcForPlane { plane, crtc } => write!(
                f,
                "plane {} references missing CRTC {}",
                plane.raw(),
                crtc.raw()
            ),
            Self::InactiveCrtcForPlane { plane, crtc } => write!(
                f,
                "plane {} references inactive CRTC {}",
                plane.raw(),
                crtc.raw()
            ),
            Self::PartialPlaneBinding { plane } => write!(
                f,
                "plane {} has a partial framebuffer/CRTC binding",
                plane.raw()
            ),
            Self::InvalidCrtcActiveValue { crtc, value } => {
                write!(f, "CRTC {} has invalid ACTIVE value {value}", crtc.raw())
            }
            Self::ActiveCrtcWithoutMode { crtc } => {
                write!(f, "active CRTC {} has no mode blob", crtc.raw())
            }
        }
    }
}
impl std::error::Error for DrmScanoutTopologyError {}
