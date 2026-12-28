// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates complete per-device resource installation before KMS submission.

use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fmt,
};

use aurea_display::{DisplayPreparedKmsRouteResources, DisplayTargetRoute};
use aurea_drm::DrmDeviceIdentity;

use super::super::DisplayDeviceOwner;
use super::admission::AdmittedDisplayDeviceTransition;
use super::observation::{DisplayNativeResourcePreparationError, DisplayTopologyAdmissionError};

/// Failure while installing the complete prepared-resource set across devices.
#[derive(Debug)]
pub(crate) enum DisplayTopologyResourceBatchError {
    DuplicateOwner(DrmDeviceIdentity),
    DuplicateTransition(DrmDeviceIdentity),
    DuplicateResourceSet(DrmDeviceIdentity),
    TransitionIdentityDeviceMismatch {
        expected: DrmDeviceIdentity,
        actual: DrmDeviceIdentity,
    },
    ResourceRouteDeviceMismatch {
        batch_device: DrmDeviceIdentity,
        route_device: DrmDeviceIdentity,
        connector: aurea_drm::DrmConnectorId,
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
}

impl fmt::Display for DisplayTopologyResourceBatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateOwner(device) => {
                write!(f, "Display owner {device} was supplied more than once")
            }
            Self::DuplicateTransition(device) => write!(
                f,
                "more than one admitted transition was supplied for {device}"
            ),
            Self::DuplicateResourceSet(device) => write!(
                f,
                "more than one prepared resource set was supplied for {device}"
            ),
            Self::TransitionIdentityDeviceMismatch { expected, actual } => write!(
                f,
                "admitted transition identity belongs to {actual}, not its declared device {expected}"
            ),
            Self::ResourceRouteDeviceMismatch {
                batch_device,
                route_device,
                connector,
            } => write!(
                f,
                "resource batch for {batch_device} contains route {route_device}/{connector:?}"
            ),
            Self::MissingOwner(device) => {
                write!(f, "no Display owner exists for admitted device {device}")
            }
            Self::MissingResourceSet(device) => write!(
                f,
                "no complete prepared resource set was supplied for {device}"
            ),
            Self::UnexpectedResourceSet(device) => write!(
                f,
                "prepared resources were supplied for unadmitted device {device}"
            ),
            Self::Prevalidation {
                device,
                source,
                rollback_failures,
            } => {
                write!(f, "prepared route validation failed for {device}: {source}")?;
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
                    "prepared resource installation failed for {device}: {source}"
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
        }
    }
}

impl Error for DisplayTopologyResourceBatchError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Prevalidation { source, .. } | Self::Install { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Installs one exact complete resource set for every admitted device.
///
/// All identities and input coverage are validated before the first slot is
/// mutated. If installation fails, every admitted Planned/Prepared transition
/// is aborted in reverse order. No KMS request is submitted by this function.
pub(crate) fn install_complete_device_resources(
    owners: &[&DisplayDeviceOwner],
    admitted: &[AdmittedDisplayDeviceTransition],
    resource_sets: Vec<(
        DrmDeviceIdentity,
        Vec<(DisplayTargetRoute, DisplayPreparedKmsRouteResources)>,
    )>,
) -> Result<(), DisplayTopologyResourceBatchError> {
    let mut owner_ids = HashSet::with_capacity(owners.len());
    for owner in owners {
        let device = owner.identity();
        if !owner_ids.insert(device) {
            return Err(DisplayTopologyResourceBatchError::DuplicateOwner(device));
        }
    }

    let mut transition_ids = HashSet::with_capacity(admitted.len());
    for transition in admitted {
        if !transition_ids.insert(transition.device) {
            return Err(DisplayTopologyResourceBatchError::DuplicateTransition(
                transition.device,
            ));
        }
        if transition.identity.device() != transition.device {
            return Err(
                DisplayTopologyResourceBatchError::TransitionIdentityDeviceMismatch {
                    expected: transition.device,
                    actual: transition.identity.device(),
                },
            );
        }
        if !owner_ids.contains(&transition.device) {
            return Err(DisplayTopologyResourceBatchError::MissingOwner(
                transition.device,
            ));
        }
    }

    let mut resource_ids = HashSet::with_capacity(resource_sets.len());
    for (device, resources) in &resource_sets {
        if !resource_ids.insert(*device) {
            return Err(DisplayTopologyResourceBatchError::DuplicateResourceSet(
                *device,
            ));
        }
        if !transition_ids.contains(device) {
            return Err(DisplayTopologyResourceBatchError::UnexpectedResourceSet(
                *device,
            ));
        }
        if let Some((route, _)) = resources.iter().find(|(route, _)| route.device != *device) {
            return Err(
                DisplayTopologyResourceBatchError::ResourceRouteDeviceMismatch {
                    batch_device: *device,
                    route_device: route.device,
                    connector: route.connector,
                },
            );
        }
    }
    for transition in admitted {
        if !resource_ids.contains(&transition.device) {
            return Err(DisplayTopologyResourceBatchError::MissingResourceSet(
                transition.device,
            ));
        }
    }

    // Validate every exact route set against its active plan before the
    // first transition slot is changed from Planned to Prepared.
    for (device, resources) in &resource_sets {
        let transition = admitted
            .iter()
            .find(|transition| transition.device == *device)
            .expect("resource device coverage was validated above");
        let owner = owners
            .iter()
            .copied()
            .find(|owner| owner.identity() == *device)
            .expect("owner coverage was validated above");
        let routes = resources
            .iter()
            .map(|(route, _)| *route)
            .collect::<Vec<_>>();
        if let Err(source) =
            owner.validate_native_transition_resource_routes(transition.identity, &routes)
        {
            let rollback_failures = rollback_admitted_transitions(owners, admitted);
            return Err(DisplayTopologyResourceBatchError::Prevalidation {
                device: *device,
                source,
                rollback_failures,
            });
        }
    }

    let mut pending = resource_sets.into_iter().collect::<HashMap<_, _>>();
    for transition in admitted {
        let Some(resources) = pending.remove(&transition.device) else {
            // Coverage was validated above; retain a defensive typed failure.
            return Err(DisplayTopologyResourceBatchError::MissingResourceSet(
                transition.device,
            ));
        };
        let device = transition.device;
        let owner = owners
            .iter()
            .copied()
            .find(|owner| owner.identity() == device)
            .ok_or(DisplayTopologyResourceBatchError::MissingOwner(device))?;

        if let Err(source) =
            owner.install_native_transition_resources(transition.identity, resources)
        {
            let rollback_failures = rollback_admitted_transitions(owners, admitted);
            return Err(DisplayTopologyResourceBatchError::Install {
                device,
                source,
                rollback_failures,
            });
        }
    }

    Ok(())
}

/// Aborts all admitted transitions in reverse order and preserves every failure.
fn rollback_admitted_transitions(
    owners: &[&DisplayDeviceOwner],
    admitted: &[AdmittedDisplayDeviceTransition],
) -> Vec<(DrmDeviceIdentity, DisplayTopologyAdmissionError)> {
    let mut failures = Vec::new();
    for transition in admitted.iter().rev() {
        let Some(owner) = owners
            .iter()
            .copied()
            .find(|owner| owner.identity() == transition.device)
        else {
            failures.push((
                transition.device,
                DisplayTopologyAdmissionError::RuntimeBorrowed,
            ));
            continue;
        };
        if let Err(error) = owner.abort_unsubmitted_topology_transition(transition.identity) {
            failures.push((transition.device, error));
        }
    }
    failures
}
