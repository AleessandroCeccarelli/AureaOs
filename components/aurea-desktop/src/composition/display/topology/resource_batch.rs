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
use super::admission::{AdmittedDisplayDeviceTransition, rollback_admitted_transitions};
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
    MissingScanoutFramebuffer {
        device: DrmDeviceIdentity,
        connector: aurea_drm::DrmConnectorId,
    },
    MissingNativeModeBlob {
        device: DrmDeviceIdentity,
        connector: aurea_drm::DrmConnectorId,
    },
    DuplicateCrtcScanout {
        device: DrmDeviceIdentity,
        crtc: aurea_drm::DrmCrtcId,
        first_connector: aurea_drm::DrmConnectorId,
        second_connector: aurea_drm::DrmConnectorId,
    },
    DuplicatePlaneScanout {
        device: DrmDeviceIdentity,
        plane: aurea_drm::DrmPlaneId,
        first_connector: aurea_drm::DrmConnectorId,
        second_connector: aurea_drm::DrmConnectorId,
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
        source: Box<DisplayTopologyResourceBatchError>,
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
            Self::MissingScanoutFramebuffer { device, connector } => write!(
                f,
                "prepared route {device}/{connector:?} has no owned scanout framebuffer"
            ),
            Self::MissingNativeModeBlob { device, connector } => write!(
                f,
                "prepared route {device}/{connector:?} has no native mode blob"
            ),
            Self::DuplicateCrtcScanout {
                device,
                crtc,
                first_connector,
                second_connector,
            } => write!(
                f,
                "routes {device}/{first_connector:?} and {device}/{second_connector:?} both own independent scanout resources for CRTC {crtc:?}"
            ),
            Self::DuplicatePlaneScanout {
                device,
                plane,
                first_connector,
                second_connector,
            } => write!(
                f,
                "routes {device}/{first_connector:?} and {device}/{second_connector:?} both assign primary plane {plane:?}"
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

impl Error for DisplayTopologyResourceBatchError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Prevalidation { source, .. } | Self::Install { source, .. } => Some(source),
            Self::Rollback { source, .. } => Some(source.as_ref()),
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
    match install_complete_device_resources_inner(owners, admitted, resource_sets) {
        Ok(()) => Ok(()),
        Err(source) => Err(DisplayTopologyResourceBatchError::Rollback {
            source: Box::new(source),
            rollback_failures: rollback_admitted_transitions(owners, admitted),
        }),
    }
}

fn install_complete_device_resources_inner(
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

        // A prepared route currently owns its framebuffer independently.
        // Until clone groups have a shared per-CRTC scanout owner, accepting
        // two routes for one CRTC would install competing primary-plane state.
        let mut crtc_owners = HashMap::with_capacity(resources.len());
        let mut plane_owners = HashMap::with_capacity(resources.len());
        for (route, prepared) in resources {
            let Some(framebuffer) = prepared.framebuffer() else {
                return Err(
                    DisplayTopologyResourceBatchError::MissingScanoutFramebuffer {
                        device: *device,
                        connector: route.connector,
                    },
                );
            };
            if prepared.mode_blob().is_none() {
                return Err(DisplayTopologyResourceBatchError::MissingNativeModeBlob {
                    device: *device,
                    connector: route.connector,
                });
            }

            if let Some(first_connector) = crtc_owners.insert(route.crtc, route.connector) {
                return Err(DisplayTopologyResourceBatchError::DuplicateCrtcScanout {
                    device: *device,
                    crtc: route.crtc,
                    first_connector,
                    second_connector: route.connector,
                });
            }
            if let Some(first_connector) = plane_owners.insert(framebuffer.plane(), route.connector)
            {
                return Err(DisplayTopologyResourceBatchError::DuplicatePlaneScanout {
                    device: *device,
                    plane: framebuffer.plane(),
                    first_connector,
                    second_connector: route.connector,
                });
            }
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
            return Err(DisplayTopologyResourceBatchError::Prevalidation {
                device: *device,
                source,
                rollback_failures: Vec::new(),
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
            return Err(DisplayTopologyResourceBatchError::Install {
                device,
                source,
                rollback_failures: Vec::new(),
            });
        }
    }

    Ok(())
}
