// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Errors while binding concrete prepared resources to an immutable route plan.

use std::{error::Error, fmt};

use crate::DisplayTransitionIdentity;
use aurea_drm::{DrmConnectorId, DrmDeviceIdentity};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPreparedResourcesError {
    TransitionIdentityMismatch {
        expected: DisplayTransitionIdentity,
        actual: DisplayTransitionIdentity,
    },
    DuplicatePlannedRoute {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    DuplicateResourceRoute {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    MissingResource {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    UnexpectedResource {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    RouteMismatch {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    ModeBlobAlreadyTransferred {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    FramebufferAlreadyTransferred {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
}

impl fmt::Display for DisplayPreparedResourcesError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TransitionIdentityMismatch { expected, actual } => write!(
                formatter,
                "prepared resource identity mismatch: expected sequence {}, got {}",
                expected.sequence(),
                actual.sequence()
            ),
            Self::DuplicatePlannedRoute { device, connector } => write!(
                formatter,
                "transition plan contains duplicate target route {device}/{connector:?}"
            ),
            Self::DuplicateResourceRoute { device, connector } => write!(
                formatter,
                "prepared resources contain duplicate target route {device}/{connector:?}"
            ),
            Self::MissingResource { device, connector } => write!(
                formatter,
                "prepared resources are missing target route {device}/{connector:?}"
            ),
            Self::UnexpectedResource { device, connector } => write!(
                formatter,
                "prepared resources contain an unplanned target route {device}/{connector:?}"
            ),
            Self::RouteMismatch { device, connector } => write!(
                formatter,
                "prepared resource route differs from plan for {device}/{connector:?}"
            ),
            Self::ModeBlobAlreadyTransferred { device, connector } => write!(
                formatter,
                "prepared route mode blob was already transferred for {device}/{connector:?}"
            ),
            Self::FramebufferAlreadyTransferred { device, connector } => write!(
                formatter,
                "prepared route framebuffer was already transferred for {device}/{connector:?}"
            ),
        }
    }
}

impl Error for DisplayPreparedResourcesError {}
