// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Errors from the per-device serialized transition slot.

use std::{error::Error, fmt};

use super::{DisplayTransitionIdentity, DisplayTransitionState};
use crate::DisplayPreparedResourcesError;
use aurea_drm::DrmDeviceIdentity;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayTransitionSlotError {
    Busy(DisplayTransitionIdentity),
    SequenceExhausted,
    NoActiveTransition,
    DeviceNotActive,
    PlanDeviceMismatch {
        expected: DrmDeviceIdentity,
        actual: Option<DrmDeviceIdentity>,
    },
    PreparedResources(DisplayPreparedResourcesError),
    GroupPreparedResourcesMismatch,
    StaleIdentity,
    InvalidState {
        current: DisplayTransitionState,
        requested: DisplayTransitionState,
    },
    DeviceGenerationMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for DisplayTransitionSlotError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Busy(identity) => write!(
                formatter,
                "device transition slot is occupied by sequence {}",
                identity.sequence()
            ),
            Self::SequenceExhausted => formatter.write_str("device transition sequence exhausted"),
            Self::NoActiveTransition => formatter.write_str("device transition slot is empty"),
            Self::DeviceNotActive => {
                formatter.write_str("cannot prepare a transition for an inactive device")
            }
            Self::PlanDeviceMismatch { expected, actual } => write!(
                formatter,
                "transition plan is not scoped to device {expected}; received scope {actual:?}"
            ),
            Self::PreparedResources(error) => {
                write!(formatter, "prepared transition resources rejected: {error}")
            }
            Self::GroupPreparedResourcesMismatch => formatter.write_str(
                "prepared group scanout transition does not match the slot route plan",
            ),
            Self::StaleIdentity => {
                formatter.write_str("transition identity does not match the active slot")
            }
            Self::InvalidState { current, requested } => write!(
                formatter,
                "invalid transition state change from {current:?} to {requested:?}"
            ),
            Self::DeviceGenerationMismatch { expected, actual } => write!(
                formatter,
                "transition device generation mismatch: expected {expected}, got {actual}"
            ),
        }
    }
}

impl Error for DisplayTransitionSlotError {}
