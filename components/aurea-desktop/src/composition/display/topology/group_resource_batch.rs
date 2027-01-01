// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates group-aware physical scanout installation across DRM devices.

use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fmt,
};

use aurea_display::DisplayPreparedKmsScanoutTransition;
use aurea_drm::DrmDeviceIdentity;

use super::super::DisplayDeviceOwner;
use super::admission::{AdmittedDisplayDeviceTransition, rollback_admitted_transitions};
use super::observation::{DisplayNativeResourcePreparationError, DisplayTopologyAdmissionError};

/// Failure while validating or installing group-aware scanout transitions.
#[derive(Debug)]
pub(crate) enum DisplayTopologyGroupResourceBatchError {
    DuplicateOwner(DrmDeviceIdentity),
    DuplicateTransition(DrmDeviceIdentity),
    DuplicateResourceSet(DrmDeviceIdentity),
    TransitionIdentityDeviceMismatch {
        expected: DrmDeviceIdentity,
        actual: DrmDeviceIdentity,
    },
    MissingOwner(DrmDeviceIdentity),
    MissingResourceSet(DrmDeviceIdentity),
    UnexpectedResourceSet(DrmDeviceIdentity),
    Prevalidation {
        device: DrmDeviceIdentity,
        source: DisplayNativeResourcePreparationError,
        rollback_failures: Vec<(DrmDeviceIdentity, DisplayTopologyAdmissionError)>,
    },
    Install {
        device: DrmDeviceIdentity,
        source: DisplayNativeResourcePreparationError,
        rollback_failures: Vec<(DrmDeviceIdentity, DisplayTopologyAdmissionError)>,
    },
    Rollback {
        source: Box<DisplayTopologyGroupResourceBatchError>,
        rollback_failures: Vec<(DrmDeviceIdentity, DisplayTopologyAdmissionError)>,
    },
}

impl fmt::Display for DisplayTopologyGroupResourceBatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateOwner(device) => {
                write!(f, "Display owner {device} was supplied more than once")
            }
            Self::DuplicateTransition(device) => {
                write!(
                    f,
                    "more than one admitted transition was supplied for {device}"
                )
            }
            Self::DuplicateResourceSet(device) => {
                write!(
                    f,
                    "more than one group resource set was supplied for {device}"
                )
            }
            Self::TransitionIdentityDeviceMismatch { expected, actual } => write!(
                f,
                "transition identity belongs to {actual}, not declared device {expected}"
            ),
            Self::MissingOwner(device) => {
                write!(f, "no Display owner exists for admitted device {device}")
            }
            Self::MissingResourceSet(device) => {
                write!(
                    f,
                    "no group-aware prepared resource set was supplied for {device}"
                )
            }
            Self::UnexpectedResourceSet(device) => {
                write!(
                    f,
                    "group-aware resources were supplied for unadmitted device {device}"
                )
            }
            Self::Prevalidation {
                device,
                source,
                rollback_failures,
            } => {
                write!(
                    f,
                    "group transition prevalidation failed for {device}: {source}"
                )?;
                if !rollback_failures.is_empty() {
                    write!(
                        f,
                        "; {} transition rollback(s) failed",
                        rollback_failures.len()
                    )?;
                }
                Ok(())
            }
            Self::Install {
                device,
                source,
                rollback_failures,
            } => {
                write!(
                    f,
                    "group transition installation failed for {device}: {source}"
                )?;
                if !rollback_failures.is_empty() {
                    write!(
                        f,
                        "; {} transition rollback(s) failed",
                        rollback_failures.len()
                    )?;
                }
                Ok(())
            }
            Self::Rollback {
                source,
                rollback_failures,
            } => {
                write!(f, "{source}")?;
                if !rollback_failures.is_empty() {
                    write!(
                        f,
                        "; {} transition rollback(s) failed",
                        rollback_failures.len()
                    )?;
                }
                Ok(())
            }
        }
    }
}

impl Error for DisplayTopologyGroupResourceBatchError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Prevalidation { source, .. } | Self::Install { source, .. } => Some(source),
            Self::Rollback { source, .. } => Some(source.as_ref()),
            _ => None,
        }
    }
}

/// Validates the complete worker batch before changing any transition slot.
/// Group resources remain physically owned by one bundle per device.
pub(crate) fn install_complete_device_scanout_groups(
    owners: &[&DisplayDeviceOwner],
    admitted: &[AdmittedDisplayDeviceTransition],
    resource_sets: Vec<(DrmDeviceIdentity, DisplayPreparedKmsScanoutTransition)>,
) -> Result<(), DisplayTopologyGroupResourceBatchError> {
    match install_complete_device_scanout_groups_inner(owners, admitted, resource_sets) {
        Ok(()) => Ok(()),
        Err(source) => Err(DisplayTopologyGroupResourceBatchError::Rollback {
            source: Box::new(source),
            rollback_failures: rollback_admitted_transitions(owners, admitted),
        }),
    }
}

fn install_complete_device_scanout_groups_inner(
    owners: &[&DisplayDeviceOwner],
    admitted: &[AdmittedDisplayDeviceTransition],
    resource_sets: Vec<(DrmDeviceIdentity, DisplayPreparedKmsScanoutTransition)>,
) -> Result<(), DisplayTopologyGroupResourceBatchError> {
    let mut owner_ids = HashSet::with_capacity(owners.len());
    for owner in owners {
        let device = owner.identity();
        if !owner_ids.insert(device) {
            return Err(DisplayTopologyGroupResourceBatchError::DuplicateOwner(
                device,
            ));
        }
    }

    let mut transition_ids = HashSet::with_capacity(admitted.len());
    for transition in admitted {
        if !transition_ids.insert(transition.device) {
            return Err(DisplayTopologyGroupResourceBatchError::DuplicateTransition(
                transition.device,
            ));
        }
        if transition.identity.device() != transition.device {
            return Err(
                DisplayTopologyGroupResourceBatchError::TransitionIdentityDeviceMismatch {
                    expected: transition.device,
                    actual: transition.identity.device(),
                },
            );
        }
        if !owner_ids.contains(&transition.device) {
            return Err(DisplayTopologyGroupResourceBatchError::MissingOwner(
                transition.device,
            ));
        }
    }

    let mut resource_ids = HashSet::with_capacity(resource_sets.len());
    for (device, prepared) in &resource_sets {
        if !resource_ids.insert(*device) {
            return Err(DisplayTopologyGroupResourceBatchError::DuplicateResourceSet(*device));
        }
        if !transition_ids.contains(device) {
            return Err(DisplayTopologyGroupResourceBatchError::UnexpectedResourceSet(*device));
        }
        if prepared.identity().device() != *device {
            return Err(
                DisplayTopologyGroupResourceBatchError::TransitionIdentityDeviceMismatch {
                    expected: *device,
                    actual: prepared.identity().device(),
                },
            );
        }
    }

    for transition in admitted {
        if !resource_ids.contains(&transition.device) {
            return Err(DisplayTopologyGroupResourceBatchError::MissingResourceSet(
                transition.device,
            ));
        }
    }

    // Validate every device's exact immutable plan before the first slot changes.
    for (device, prepared) in &resource_sets {
        let transition = admitted
            .iter()
            .find(|item| item.device == *device)
            .expect("transition coverage was validated above");
        let owner = owners
            .iter()
            .copied()
            .find(|item| item.identity() == *device)
            .expect("owner coverage was validated above");

        if let Err(source) =
            owner.validate_native_transition_scanout_groups(transition.identity, prepared)
        {
            return Err(DisplayTopologyGroupResourceBatchError::Prevalidation {
                device: *device,
                source,
                rollback_failures: Vec::new(),
            });
        }
    }

    let mut pending = resource_sets.into_iter().collect::<HashMap<_, _>>();
    for transition in admitted {
        let Some(prepared) = pending.remove(&transition.device) else {
            return Err(DisplayTopologyGroupResourceBatchError::MissingResourceSet(
                transition.device,
            ));
        };
        let owner = owners
            .iter()
            .copied()
            .find(|item| item.identity() == transition.device)
            .ok_or(DisplayTopologyGroupResourceBatchError::MissingOwner(
                transition.device,
            ))?;

        if let Err(source) =
            owner.install_native_transition_scanout_groups(transition.identity, prepared)
        {
            return Err(DisplayTopologyGroupResourceBatchError::Install {
                device: transition.device,
                source,
                rollback_failures: Vec::new(),
            });
        }
    }

    Ok(())
}
