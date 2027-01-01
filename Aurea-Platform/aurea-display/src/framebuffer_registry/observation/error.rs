// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Fail-closed errors for physical scanout/framebuffer ownership correlation.

use std::{error::Error, fmt};

use aurea_drm::{DrmDeviceIdentity, DrmPlaneId};

use crate::DisplayFramebufferRegistryError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisplayScanoutFramebufferObservationError {
    DeviceNotActive,
    DeviceMismatch {
        expected: DrmDeviceIdentity,
        actual: DrmDeviceIdentity,
    },
    GenerationMismatch {
        expected: u64,
        actual: u64,
    },
    DuplicatePlane(DrmPlaneId),
    PartialPlaneBinding {
        plane: DrmPlaneId,
        framebuffer_id: u64,
        crtc_id: u64,
    },
    InvalidFramebufferId {
        plane: DrmPlaneId,
        value: u64,
    },
    InvalidCrtcId {
        plane: DrmPlaneId,
        value: u64,
    },
    Registry(DisplayFramebufferRegistryError),
}

impl fmt::Display for DisplayScanoutFramebufferObservationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeviceNotActive => f.write_str(
                "cannot observe scanout framebuffer ownership for an inactive Display device",
            ),
            Self::DeviceMismatch { expected, actual } => write!(
                f,
                "scanout observation device mismatch: expected {expected:?}, got {actual:?}"
            ),
            Self::GenerationMismatch { expected, actual } => write!(
                f,
                "scanout observation generation mismatch: expected {expected}, got {actual}"
            ),
            Self::DuplicatePlane(plane) => {
                write!(f, "duplicate plane {plane:?} in scanout observation")
            }
            Self::PartialPlaneBinding {
                plane,
                framebuffer_id,
                crtc_id,
            } => write!(
                f,
                "plane {plane:?} has an incomplete scanout binding: FB_ID={framebuffer_id}, CRTC_ID={crtc_id}"
            ),
            Self::InvalidFramebufferId { plane, value } => write!(
                f,
                "plane {plane:?} exposes framebuffer ID {value} outside the supported range"
            ),
            Self::InvalidCrtcId { plane, value } => write!(
                f,
                "plane {plane:?} exposes CRTC ID {value} outside the supported range"
            ),
            Self::Registry(error) => write!(f, "framebuffer ownership lookup failed: {error}"),
        }
    }
}

impl Error for DisplayScanoutFramebufferObservationError {}
