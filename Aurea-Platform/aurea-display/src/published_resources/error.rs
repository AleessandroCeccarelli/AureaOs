// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Validation failures for the coordinated published-resource handoff.

use crate::DisplayOutputId;
use aurea_drm::{DrmConnectorId, DrmCrtcId, DrmFramebufferId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPublishedResourcePreflightError {
    WrongDevice,
    PreparedRouteCountMismatch,
    PreparedSnapshotChanged,
    DuplicateRoute { connector: DrmConnectorId },
    DuplicateOutput(DisplayOutputId),
    DuplicateCrtc(DrmCrtcId),
    DuplicateFramebuffer(DrmFramebufferId),
    MissingPreparedRoute { connector: DrmConnectorId },
    UnexpectedPreparedRoute { connector: DrmConnectorId },
    RouteMismatch { connector: DrmConnectorId },
    UnknownOutput(DisplayOutputId),
    PublishedOutputMismatch(DisplayOutputId),
    FramebufferAlreadyRegistered(DrmFramebufferId),
    FramebufferAlreadyTransferred { connector: DrmConnectorId },
    ModeBlobAlreadyTransferred { connector: DrmConnectorId },
    ModeBlobDeviceMismatch { connector: DrmConnectorId },
    ModeBlobGenerationMismatch { connector: DrmConnectorId },
    GenerationAuthorityMismatch,
}

impl std::fmt::Display for DisplayPublishedResourcePreflightError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WrongDevice => {
                f.write_str("published-resource batch belongs to another DRM device")
            }
            Self::PreparedRouteCountMismatch => {
                f.write_str("published-resource route count differs from the prepared set")
            }
            Self::PreparedSnapshotChanged => f.write_str(
                "prepared resources no longer match the validated published-resource snapshot",
            ),
            Self::DuplicateRoute { connector } => write!(
                f,
                "connector {} occurs more than once in the published-resource batch",
                connector.raw()
            ),
            Self::DuplicateOutput(output) => write!(
                f,
                "output {} occurs more than once in the published-resource batch",
                output.raw()
            ),
            Self::DuplicateCrtc(crtc) => write!(
                f,
                "CRTC {} occurs more than once in the published-resource batch",
                crtc.raw()
            ),
            Self::DuplicateFramebuffer(framebuffer) => write!(
                f,
                "framebuffer {} occurs more than once in the published-resource batch",
                framebuffer.raw()
            ),
            Self::MissingPreparedRoute { connector } => write!(
                f,
                "prepared route for connector {} is missing",
                connector.raw()
            ),
            Self::UnexpectedPreparedRoute { connector } => write!(
                f,
                "unexpected prepared route for connector {}",
                connector.raw()
            ),
            Self::RouteMismatch { connector } => write!(
                f,
                "published route for connector {} differs from its prepared route",
                connector.raw()
            ),
            Self::UnknownOutput(output) => {
                write!(f, "published output {} does not exist", output.raw())
            }
            Self::PublishedOutputMismatch(output) => write!(
                f,
                "published output {} does not match its route and generation",
                output.raw()
            ),
            Self::FramebufferAlreadyRegistered(framebuffer) => write!(
                f,
                "framebuffer {} is already owned by the active registry",
                framebuffer.raw()
            ),
            Self::FramebufferAlreadyTransferred { connector } => write!(
                f,
                "framebuffer for connector {} was already transferred",
                connector.raw()
            ),
            Self::ModeBlobAlreadyTransferred { connector } => write!(
                f,
                "mode blob for connector {} was already transferred",
                connector.raw()
            ),
            Self::ModeBlobDeviceMismatch { connector } => write!(
                f,
                "mode blob for connector {} belongs to another DRM device",
                connector.raw()
            ),
            Self::ModeBlobGenerationMismatch { connector } => write!(
                f,
                "mode blob for connector {} belongs to another DRM device generation",
                connector.raw()
            ),
            Self::GenerationAuthorityMismatch => f.write_str(
                "published output or presentation target is not active in the device generation authority",
            ),
        }
    }
}

impl std::error::Error for DisplayPublishedResourcePreflightError {}
