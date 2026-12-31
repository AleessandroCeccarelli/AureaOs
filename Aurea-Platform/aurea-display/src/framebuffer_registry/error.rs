// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Errors from the Display-owned framebuffer guard registry.

use std::{error::Error, fmt};

use aurea_drm::{DrmDeviceIdentity, DrmFramebufferId};
use aurea_kms::KmsPresentationTargetId;

use crate::DisplayOutputId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisplayFramebufferRegistryError {
    DeviceNotActive,
    InvalidDeviceGeneration,
    CapacityReservationFailed,
    LifecycleLeaseAdmission(aurea_kms::DrmDeviceLifecycleError),
    LifecycleLeaseRollbackFailed,
    OutputNotDetached(DisplayOutputId),
    UnknownOutput(DisplayOutputId),
    OutputGenerationMismatch {
        expected: u64,
        actual: u64,
    },
    OutputDeviceMismatch {
        expected: DrmDeviceIdentity,
        actual: DrmDeviceIdentity,
    },
    DuplicateFramebuffer {
        device: DrmDeviceIdentity,
        framebuffer: DrmFramebufferId,
    },
    MissingFramebuffer {
        device: DrmDeviceIdentity,
        framebuffer: DrmFramebufferId,
    },
    DuplicateRetirementId {
        device: DrmDeviceIdentity,
        framebuffer: DrmFramebufferId,
    },
    FramebufferSourceMismatch {
        framebuffer: DrmFramebufferId,
        output: DisplayOutputId,
        generation: u64,
    },
    DeviceGenerationMismatch {
        expected: u64,
        actual: u64,
    },
    CompletionSequenceMismatch {
        expected: u64,
        actual: u64,
    },
    FramebufferOwnerMismatch {
        framebuffer: DrmFramebufferId,
        target: KmsPresentationTargetId,
        generation: u64,
    },
}

impl fmt::Display for DisplayFramebufferRegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CapacityReservationFailed => formatter
                .write_str("unable to reserve framebuffer registry capacity for a published batch"),
            Self::LifecycleLeaseAdmission(error) => write!(formatter, "unable to acquire framebuffer lifecycle lease: {error}"),
            Self::LifecycleLeaseRollbackFailed => formatter.write_str("framebuffer registration failed and its lifecycle lease rollback could not be completed"),
            Self::DeviceNotActive => formatter
                .write_str("cannot register or retire framebuffers for an inactive Display device"),
            Self::InvalidDeviceGeneration => formatter.write_str("framebuffer ownership requires a non-zero device generation"),
            Self::OutputNotDetached(output) => write!(
                formatter,
                "output {} has no confirmed scanout-detach record",
                output.raw()
            ),
            Self::UnknownOutput(output) => {
                write!(formatter, "unknown Display output {}", output.raw())
            }
            Self::OutputGenerationMismatch { expected, actual } => write!(
                formatter,
                "framebuffer output generation mismatch: expected {expected}, got {actual}"
            ),
            Self::OutputDeviceMismatch { expected, actual } => write!(
                formatter,
                "framebuffer device mismatch: expected {expected}, got {actual}"
            ),
            Self::DuplicateFramebuffer {
                device,
                framebuffer,
            } => write!(
                formatter,
                "framebuffer {framebuffer:?} is already owned on device {device}"
            ),
            Self::MissingFramebuffer {
                device,
                framebuffer,
            } => write!(
                formatter,
                "retired framebuffer {framebuffer:?} has no owned guard on device {device}"
            ),
            Self::DuplicateRetirementId {
                device,
                framebuffer,
            } => write!(
                formatter,
                "retirement list contains framebuffer {framebuffer:?} more than once on device {device}"
            ),
            Self::FramebufferSourceMismatch { framebuffer, output, generation } => write!(
                formatter,
                "framebuffer {framebuffer:?} is not registered to output {} generation {generation}",
                output.raw()
            ),
            Self::DeviceGenerationMismatch { expected, actual } => write!(
                formatter,
                "page-flip device generation mismatch: expected {expected}, got {actual}"
            ),
            Self::CompletionSequenceMismatch { expected, actual } => write!(
                formatter,
                "page-flip retirement sequence mismatch: expected {expected}, got {actual}"
            ),
            Self::FramebufferOwnerMismatch {
                framebuffer,
                target,
                generation,
            } => write!(
                formatter,
                "framebuffer {framebuffer:?} is not owned by presentation target {} generation {generation}",
                target.raw()
            ),
        }
    }
}

impl Error for DisplayFramebufferRegistryError {}

/// A retirement operation either failed validation or retained a guard after
/// its explicit destruction operation failed.
#[derive(Debug)]
pub enum DisplayFramebufferRetirementError<E> {
    Validation(DisplayFramebufferRegistryError),
    Lifecycle(aurea_kms::DrmDeviceLifecycleError),
    Destruction {
        framebuffer: DrmFramebufferId,
        error: E,
    },
}

impl<E: fmt::Display> fmt::Display for DisplayFramebufferRetirementError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(error) => {
                write!(formatter, "framebuffer retirement rejected: {error}")
            }
            Self::Lifecycle(error) => {
                write!(
                    formatter,
                    "framebuffer guard was destroyed but its lifecycle lease could not be released: {error}"
                )
            }
            Self::Destruction { framebuffer, error } => write!(
                formatter,
                "failed to destroy retired framebuffer {framebuffer:?}: {error}"
            ),
        }
    }
}

impl<E: Error + 'static> Error for DisplayFramebufferRetirementError<E> {}
