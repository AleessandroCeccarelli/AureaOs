// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure multi-device Display topology reconciliation.
//!
//! This module consumes completed, data-only DRM observations. It never scans
//! devices, selects a CRTC, mutates KMS state, registers outputs or retires them.

use crate::{DisplayOutputId, DisplayOutputRegistry};
use aurea_desktop_api::display::{DisplayIdentityEvidence, DisplayIdentityMatch};
use aurea_drm::{
    DrmConnectorId, DrmConnectorStatus, DrmCrtcId, DrmDeviceIdentity, DrmResourceSnapshot,
};
use std::collections::HashMap;
use std::collections::HashSet;

/// One connector observation enriched with identity evidence and a CRTC
/// assignment already selected by the KMS routing policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayConnectorObservation {
    pub device: DrmDeviceIdentity,
    pub connector: DrmConnectorId,
    pub status: DrmConnectorStatus,
    pub identity: Option<DisplayIdentityEvidence>,
    pub assigned_crtc: Option<DrmCrtcId>,
}

/// One completed kernel resource scan plus evidence and routing decisions
/// produced by their owning discovery/KMS policies.
#[derive(Debug, Clone)]
pub struct DisplayDeviceResourceObservation {
    pub device: DrmDeviceIdentity,
    pub resources: DrmResourceSnapshot,
    pub identity_evidence: HashMap<DrmConnectorId, DisplayIdentityEvidence>,
    pub crtc_assignments: HashMap<DrmConnectorId, DrmCrtcId>,
}

/// One device's complete KMS allocation result. Assignments are produced by
/// the KMS allocator from the matching discovery snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayDeviceKmsAllocation {
    pub device: DrmDeviceIdentity,
    /// Discovery revision that produced these connector/encoder/CRTC assignments.
    pub discovery_revision: u64,
    pub assignments: Vec<aurea_kms::KmsConnectorRouteAssignment>,
}

/// A validated route retained alongside the ordinary topology observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayKmsRouteObservation {
    pub device: DrmDeviceIdentity,
    pub connector: DrmConnectorId,
    pub encoder_id: u32,
    pub crtc: DrmCrtcId,
    pub mode: aurea_drm::DrmDisplayMode,
    pub clone_group: Option<u64>,
}

/// Complete topology input after discovery and KMS allocation have been joined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayTopologyInput {
    pub observation: DisplayTopologyObservation,
    pub routes: Vec<DisplayKmsRouteObservation>,
}

impl DisplayTopologyInput {
    /// Converts only additions from the canonical route-transition plan
    /// into unpublished registrations for one device. The route and identity
    /// must still match the exact observation used to prepare the plan.
    pub fn registrations_for_transition_device(
        &self,
        plan: &crate::DisplayRouteTransitionPlan,
        device: DrmDeviceIdentity,
    ) -> Result<Vec<crate::DisplayOutputRegistration>, DisplayTopologyError> {
        let mut registrations = Vec::new();
        let mut seen = HashSet::new();

        for addition in plan
            .additions
            .iter()
            .filter(|item| item.route.device == device)
        {
            let route = addition.route;
            if !seen.insert(route.connector) {
                return Err(DisplayTopologyError::DuplicateKmsConnectorAssignment {
                    device,
                    connector: route.connector,
                });
            }
            let observation = self
                .observation
                .connectors
                .iter()
                .find(|item| item.device == device && item.connector == route.connector)
                .ok_or(DisplayTopologyError::RegistrationObservationMismatch {
                    device,
                    connector: route.connector,
                })?;

            if observation.identity.as_ref() != Some(&addition.identity)
                || observation.assigned_crtc != Some(route.crtc)
                || observation.status != DrmConnectorStatus::Connected
            {
                return Err(DisplayTopologyError::RegistrationObservationMismatch {
                    device,
                    connector: route.connector,
                });
            }

            let matching_routes = self
                .routes
                .iter()
                .filter(|item| item.device == device && item.connector == route.connector)
                .collect::<Vec<_>>();
            if matching_routes.len() != 1 {
                return Err(DisplayTopologyError::DuplicateKmsConnectorAssignment {
                    device,
                    connector: route.connector,
                });
            }
            let validated = matching_routes[0];
            if validated.crtc != route.crtc
                || validated.encoder_id != route.encoder_id
                || validated.mode != route.mode
                || validated.clone_group != route.clone_group
            {
                return Err(DisplayTopologyError::RegistrationRouteMismatch {
                    device,
                    connector: route.connector,
                });
            }

            registrations.push(crate::DisplayOutputRegistration {
                device,
                connector: route.connector,
                crtc: route.crtc,
                identity: addition.identity.clone(),
                route: Some(crate::DisplayOutputRoute {
                    encoder_id: route.encoder_id,
                    mode: route.mode,
                    clone_group: route.clone_group,
                }),
            });
        }

        Ok(registrations)
    }

    /// Converts only the new outputs from a reconciled topology plan into
    /// unpublished registrations for one DRM device. Every registration
    /// must be backed by the exact observation and validated KMS route that
    /// produced this topology input.
    pub fn registrations_for_device(
        &self,
        plan: &DisplayTopologyPlan,
        device: DrmDeviceIdentity,
    ) -> Result<Vec<crate::DisplayOutputRegistration>, DisplayTopologyError> {
        let mut registrations = Vec::new();
        let mut seen = HashSet::new();

        for new_output in plan
            .new_outputs
            .iter()
            .filter(|item| item.observation.device == device)
        {
            let observation = &new_output.observation;
            if !seen.insert(observation.connector) {
                return Err(DisplayTopologyError::DuplicateKmsConnectorAssignment {
                    device,
                    connector: observation.connector,
                });
            }
            if !self
                .observation
                .connectors
                .iter()
                .any(|item| item == observation)
            {
                return Err(DisplayTopologyError::RegistrationObservationMismatch {
                    device,
                    connector: observation.connector,
                });
            }
            let identity = observation.identity.clone().ok_or(
                DisplayTopologyError::RegistrationMissingIdentity {
                    device,
                    connector: observation.connector,
                },
            )?;
            let route = self
                .routes
                .iter()
                .find(|route| route.device == device && route.connector == observation.connector)
                .ok_or(DisplayTopologyError::RegistrationMissingRoute {
                    device,
                    connector: observation.connector,
                })?;

            if route.crtc
                != observation.assigned_crtc.ok_or(
                    DisplayTopologyError::RegistrationMissingRoute {
                        device,
                        connector: observation.connector,
                    },
                )?
            {
                return Err(DisplayTopologyError::RegistrationRouteMismatch {
                    device,
                    connector: observation.connector,
                });
            }
            if self
                .routes
                .iter()
                .filter(|item| item.device == device && item.connector == observation.connector)
                .count()
                != 1
            {
                return Err(DisplayTopologyError::DuplicateKmsConnectorAssignment {
                    device,
                    connector: observation.connector,
                });
            }

            registrations.push(crate::DisplayOutputRegistration {
                device,
                connector: observation.connector,
                crtc: route.crtc,
                identity,
                route: Some(crate::DisplayOutputRoute {
                    encoder_id: route.encoder_id,
                    mode: route.mode,
                    clone_group: route.clone_group,
                }),
            });
        }

        Ok(registrations)
    }
}

impl DisplayTopologyObservation {
    /// Joins discovery snapshots with the complete KMS allocation results.
    ///
    /// The adapter validates device/connector membership, encoder and CRTC
    /// inventory, supported timings, and clone-group/CRTC ownership before
    /// producing any topology input. It performs no I/O and mutates no owner.
    pub fn from_discovery_allocations(
        snapshots: &[crate::DisplayDeviceDiscoverySnapshot],
        allocations: &[DisplayDeviceKmsAllocation],
    ) -> Result<DisplayTopologyInput, DisplayTopologyError> {
        let mut snapshots_by_device = HashMap::new();
        for snapshot in snapshots {
            if snapshots_by_device
                .insert(snapshot.device, snapshot)
                .is_some()
            {
                return Err(DisplayTopologyError::DuplicateDeviceScan(snapshot.device));
            }
        }

        let mut allocations_by_device = HashMap::new();
        for allocation in allocations {
            let Some(snapshot) = snapshots_by_device.get(&allocation.device) else {
                return Err(DisplayTopologyError::KmsAllocationForUnknownDevice(
                    allocation.device,
                ));
            };
            if allocation.discovery_revision != snapshot.discovery_revision() {
                return Err(DisplayTopologyError::KmsAllocationRevisionMismatch {
                    device: allocation.device,
                    expected: snapshot.discovery_revision(),
                    actual: allocation.discovery_revision,
                });
            }
            if allocations_by_device
                .insert(allocation.device, allocation)
                .is_some()
            {
                return Err(DisplayTopologyError::DuplicateKmsAllocation(
                    allocation.device,
                ));
            }
        }

        for snapshot in snapshots {
            if !allocations_by_device.contains_key(&snapshot.device) {
                return Err(DisplayTopologyError::MissingKmsAllocation(snapshot.device));
            }
        }

        let mut observed_devices = Vec::with_capacity(snapshots.len());
        let mut connectors = Vec::new();
        let mut routes = Vec::new();

        for snapshot in snapshots {
            observed_devices.push(snapshot.device);

            let mut resource_connectors = HashSet::new();
            for resource in snapshot.resources.connectors() {
                if !resource_connectors.insert(resource.connector()) {
                    return Err(DisplayTopologyError::DuplicateResourceConnector {
                        device: snapshot.device,
                        connector: resource.connector(),
                    });
                }
            }
            let mut discovery_connectors = HashSet::new();
            for discovery in &snapshot.connectors {
                if !discovery_connectors.insert(discovery.connector) {
                    return Err(DisplayTopologyError::DuplicateDiscoveryConnector {
                        device: snapshot.device,
                        connector: discovery.connector,
                    });
                }
                if !resource_connectors.contains(&discovery.connector) {
                    return Err(
                        DisplayTopologyError::DiscoveryConnectorMissingFromResources {
                            device: snapshot.device,
                            connector: discovery.connector,
                        },
                    );
                }
            }
            if let Some(connector) = resource_connectors.difference(&discovery_connectors).next() {
                return Err(
                    DisplayTopologyError::ResourceConnectorMissingFromDiscovery {
                        device: snapshot.device,
                        connector: *connector,
                    },
                );
            }

            let mut assignments = HashMap::new();
            let allocation = allocations_by_device.get(&snapshot.device).copied();

            if let Some(allocation) = allocation {
                let mut occupied_crtcs: HashMap<
                    DrmCrtcId,
                    (Option<u64>, aurea_drm::DrmDisplayMode),
                > = HashMap::new();
                let mut clone_groups: HashMap<u64, (DrmCrtcId, aurea_drm::DrmDisplayMode)> =
                    HashMap::new();

                for assignment in &allocation.assignments {
                    let connector = assignment.connector;
                    if assignments.insert(connector, *assignment).is_some() {
                        return Err(DisplayTopologyError::DuplicateKmsConnectorAssignment {
                            device: snapshot.device,
                            connector,
                        });
                    }
                    let discovery = snapshot
                        .connectors
                        .iter()
                        .find(|item| item.connector == connector)
                        .ok_or(DisplayTopologyError::KmsAssignmentForUnknownConnector {
                            device: snapshot.device,
                            connector,
                        })?;
                    if discovery.status != DrmConnectorStatus::Connected {
                        return Err(
                            DisplayTopologyError::KmsAssignmentForDisconnectedConnector {
                                device: snapshot.device,
                                connector,
                            },
                        );
                    }

                    let resource = snapshot
                        .resources
                        .connectors()
                        .iter()
                        .find(|item| item.connector() == connector)
                        .ok_or(DisplayTopologyError::KmsAssignmentForUnknownConnector {
                            device: snapshot.device,
                            connector,
                        })?;

                    if !resource.modes().contains(&assignment.mode) {
                        return Err(DisplayTopologyError::KmsAssignmentUsesUnsupportedMode {
                            device: snapshot.device,
                            connector,
                        });
                    }
                    if let Some(encoder_id) = assignment.encoder_id {
                        if !resource.encoders().contains(&encoder_id) {
                            return Err(DisplayTopologyError::KmsAssignmentUsesUnknownEncoder {
                                device: snapshot.device,
                                connector,
                            });
                        }
                    }
                    if let Some(crtc) = assignment.crtc {
                        if !snapshot.resources.crtcs().contains(&crtc) {
                            return Err(DisplayTopologyError::KmsAssignmentUsesUnknownCrtc {
                                device: snapshot.device,
                                connector,
                            });
                        }
                        let Some(encoder_id) = assignment.encoder_id else {
                            return Err(DisplayTopologyError::KmsAssignmentUsesUnknownEncoder {
                                device: snapshot.device,
                                connector,
                            });
                        };
                        let routing = discovery.routing.as_ref().map_err(|_| {
                            DisplayTopologyError::KmsAssignmentRoutingUnavailable {
                                device: snapshot.device,
                                connector,
                            }
                        })?;
                        if routing.connector_id != connector {
                            return Err(
                                DisplayTopologyError::KmsAssignmentRoutingConnectorMismatch {
                                    device: snapshot.device,
                                    connector,
                                },
                            );
                        }
                        let encoder = routing
                            .encoders
                            .iter()
                            .find(|item| item.encoder_id == encoder_id)
                            .ok_or(DisplayTopologyError::KmsAssignmentUsesUnknownEncoder {
                                device: snapshot.device,
                                connector,
                            })?;
                        if !encoder.compatible_crtcs.contains(&crtc) {
                            return Err(DisplayTopologyError::KmsAssignmentUsesIncompatibleCrtc {
                                device: snapshot.device,
                                connector,
                            });
                        }
                        if assignment.clone_group == Some(0) {
                            return Err(DisplayTopologyError::InvalidCloneGroup {
                                device: snapshot.device,
                                connector,
                            });
                        }

                        if let Some((group_crtc, group_mode)) = assignment
                            .clone_group
                            .and_then(|group| clone_groups.get(&group).copied())
                        {
                            if group_crtc != crtc || group_mode != assignment.mode {
                                return Err(DisplayTopologyError::InconsistentCloneGroup {
                                    device: snapshot.device,
                                    connector,
                                });
                            }
                        }

                        if let Some((existing_group, existing_mode)) = occupied_crtcs.get(&crtc) {
                            let shared = assignment.clone_group.is_some()
                                && assignment.clone_group == *existing_group
                                && assignment.mode == *existing_mode;
                            if !shared {
                                return Err(DisplayTopologyError::CrtcOwnershipConflict {
                                    device: snapshot.device,
                                    connector,
                                });
                            }
                        } else {
                            occupied_crtcs.insert(crtc, (assignment.clone_group, assignment.mode));
                        }

                        if let Some(group) = assignment.clone_group {
                            clone_groups.entry(group).or_insert((crtc, assignment.mode));
                        }
                        routes.push(DisplayKmsRouteObservation {
                            device: snapshot.device,
                            connector,
                            encoder_id,
                            crtc,
                            mode: assignment.mode,
                            clone_group: assignment.clone_group,
                        });
                    } else if assignment.encoder_id.is_some() {
                        return Err(DisplayTopologyError::KmsAssignmentUsesUnknownCrtc {
                            device: snapshot.device,
                            connector,
                        });
                    }
                }
            }

            for discovery in &snapshot.connectors {
                let assignment = assignments.get(&discovery.connector);
                connectors.push(DisplayConnectorObservation {
                    device: snapshot.device,
                    connector: discovery.connector,
                    status: discovery.status,
                    identity: discovery.identity_evidence(),
                    assigned_crtc: assignment.and_then(|item| item.crtc),
                });
            }
        }

        observed_devices.sort_unstable();
        connectors.sort_by_key(|item| (item.device, item.connector));
        routes.sort_by_key(|item| (item.device, item.connector));

        Ok(DisplayTopologyInput {
            observation: DisplayTopologyObservation {
                observed_devices,
                connectors,
            },
            routes,
        })
    }
}

/// Complete observation set for one reconciliation pass.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DisplayTopologyObservation {
    /// Device identities for which a complete scan finished, including devices
    /// that currently report zero connectors.
    pub observed_devices: Vec<DrmDeviceIdentity>,
    pub connectors: Vec<DisplayConnectorObservation>,
}

impl DisplayTopologyObservation {
    /// Converts complete per-device DRM snapshots into one domain observation.
    ///
    /// EDID parsing and CRTC selection remain owned by their discovery and KMS
    /// policies. This adapter only joins their already-validated results to
    /// the connector inventory; it performs no I/O and makes no assignments.
    pub fn from_device_scans(
        scans: &[DisplayDeviceResourceObservation],
    ) -> Result<Self, DisplayTopologyError> {
        let mut observed_devices = Vec::with_capacity(scans.len());
        let mut connectors = Vec::new();
        let mut seen_devices = HashSet::new();

        for scan in scans {
            if !seen_devices.insert(scan.device) {
                return Err(DisplayTopologyError::DuplicateDeviceScan(scan.device));
            }
            observed_devices.push(scan.device);

            for connector in scan.identity_evidence.keys() {
                if !scan
                    .resources
                    .connectors()
                    .iter()
                    .any(|item| item.connector() == *connector)
                {
                    return Err(DisplayTopologyError::EvidenceForUnknownConnector {
                        device: scan.device,
                        connector: *connector,
                    });
                }
            }
            for connector in scan.crtc_assignments.keys() {
                let Some(resource) = scan
                    .resources
                    .connectors()
                    .iter()
                    .find(|item| item.connector() == *connector)
                else {
                    return Err(DisplayTopologyError::AssignmentForUnknownConnector {
                        device: scan.device,
                        connector: *connector,
                    });
                };
                if resource.status() != DrmConnectorStatus::Connected {
                    return Err(DisplayTopologyError::AssignmentForDisconnectedConnector {
                        device: scan.device,
                        connector: *connector,
                    });
                }
            }

            for resource in scan.resources.connectors() {
                connectors.push(DisplayConnectorObservation {
                    device: scan.device,
                    connector: resource.connector(),
                    status: resource.status(),
                    identity: scan.identity_evidence.get(&resource.connector()).cloned(),
                    assigned_crtc: scan.crtc_assignments.get(&resource.connector()).copied(),
                });
            }
        }

        observed_devices.sort_unstable();
        connectors.sort_by_key(|item| (item.device, item.connector));
        Ok(Self {
            observed_devices,
            connectors,
        })
    }
}

/// A connected connector that can be associated with an existing logical output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetainedDisplayOutput {
    pub output: DisplayOutputId,
    pub observation: DisplayConnectorObservation,
}

/// A connected connector that needs a new logical output identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDisplayOutput {
    pub observation: DisplayConnectorObservation,
}

/// An active output absent from the latest complete observation.
/// This is a retirement candidate only; it is not permission to release resources.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissingDisplayOutput {
    pub output: DisplayOutputId,
}

/// A connected connector that cannot yet be safely associated or activated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnresolvedDisplayConnector {
    MissingIdentity {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    IdentityNeedsReview {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    IdentityAmbiguous {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    MissingCrtcAssignment {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
}

/// Errors indicate an internally inconsistent or incomplete observation.
/// The caller must discard the whole plan rather than partially apply it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayTopologyError {
    DuplicateDeviceScan(DrmDeviceIdentity),
    DuplicateDeviceConnector {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    MissingActiveDeviceObservation(DrmDeviceIdentity),
    EvidenceForUnknownConnector {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    AssignmentForUnknownConnector {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    AssignmentForDisconnectedConnector {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    DuplicateDiscoveryConnector {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    DuplicateResourceConnector {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    DiscoveryConnectorMissingFromResources {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    ResourceConnectorMissingFromDiscovery {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    KmsAssignmentRoutingUnavailable {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    KmsAssignmentRoutingConnectorMismatch {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    KmsAssignmentUsesIncompatibleCrtc {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    DuplicateKmsAllocation(DrmDeviceIdentity),
    MissingKmsAllocation(DrmDeviceIdentity),
    KmsAllocationForUnknownDevice(DrmDeviceIdentity),
    KmsAllocationRevisionMismatch {
        device: DrmDeviceIdentity,
        expected: u64,
        actual: u64,
    },
    DuplicateKmsConnectorAssignment {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    KmsAssignmentForUnknownConnector {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    KmsAssignmentForDisconnectedConnector {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    KmsAssignmentUsesUnsupportedMode {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    KmsAssignmentUsesUnknownEncoder {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    KmsAssignmentUsesUnknownCrtc {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    InvalidCloneGroup {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    InconsistentCloneGroup {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    CrtcOwnershipConflict {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    RegistrationObservationMismatch {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    RegistrationMissingIdentity {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    RegistrationMissingRoute {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    RegistrationRouteMismatch {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
}

/// A non-mutating reconciliation result spanning every registered DRM device.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DisplayTopologyPlan {
    pub retained: Vec<RetainedDisplayOutput>,
    pub new_outputs: Vec<NewDisplayOutput>,
    pub missing_outputs: Vec<MissingDisplayOutput>,
    pub unresolved: Vec<UnresolvedDisplayConnector>,
}

impl DisplayTopologyPlan {
    pub fn reconcile(
        registry: &DisplayOutputRegistry,
        observation: &DisplayTopologyObservation,
        active_devices: &[DrmDeviceIdentity],
    ) -> Result<Self, DisplayTopologyError> {
        let mut seen_devices = HashSet::new();
        for device in &observation.observed_devices {
            if !seen_devices.insert(*device) {
                return Err(DisplayTopologyError::MissingActiveDeviceObservation(
                    *device,
                ));
            }
        }
        let mut seen_connectors = HashSet::new();

        for item in &observation.connectors {
            if !seen_connectors.insert((item.device, item.connector)) {
                return Err(DisplayTopologyError::DuplicateDeviceConnector {
                    device: item.device,
                    connector: item.connector,
                });
            }
        }

        for device in active_devices {
            if !seen_devices.contains(device) {
                return Err(DisplayTopologyError::MissingActiveDeviceObservation(
                    *device,
                ));
            }
        }

        let mut plan = Self::default();
        let mut retained_ids = HashSet::new();

        for item in observation
            .connectors
            .iter()
            .filter(|item| item.status == DrmConnectorStatus::Connected)
        {
            let Some(identity) = item.identity.as_ref() else {
                plan.unresolved
                    .push(UnresolvedDisplayConnector::MissingIdentity {
                        device: item.device,
                        connector: item.connector,
                    });
                continue;
            };

            let output_id = match registry.resolve_physical_identity(identity) {
                DisplayIdentityMatch::Unique(id) => DisplayOutputId::from_raw(id.0),
                DisplayIdentityMatch::Ambiguous => {
                    plan.unresolved
                        .push(UnresolvedDisplayConnector::IdentityAmbiguous {
                            device: item.device,
                            connector: item.connector,
                        });
                    continue;
                }
                DisplayIdentityMatch::NeedsReview => {
                    plan.unresolved
                        .push(UnresolvedDisplayConnector::IdentityNeedsReview {
                            device: item.device,
                            connector: item.connector,
                        });
                    continue;
                }
                DisplayIdentityMatch::NotFound => None,
            };

            if let Some(output) = output_id {
                // A physical match remains present even when routing has not
                // assigned a CRTC yet. Never classify it as disconnected.
                if registry.get(output).is_some() {
                    retained_ids.insert(output);
                }
            }

            let Some(crtc) = item.assigned_crtc else {
                plan.unresolved
                    .push(UnresolvedDisplayConnector::MissingCrtcAssignment {
                        device: item.device,
                        connector: item.connector,
                    });
                continue;
            };

            if let Some(output) = output_id {
                if let Some(existing) = registry.get(output) {
                    if existing.device() == item.device
                        && existing.connector() == item.connector
                        && existing.crtc() == crtc
                    {
                        retained_ids.insert(output);
                        plan.retained.push(RetainedDisplayOutput {
                            output,
                            observation: item.clone(),
                        });
                    } else {
                        // A physical match on a new connector/device/CRTC is
                        // retained as an explicit rebind candidate. The apply
                        // phase must retire the old incarnation safely first.
                        retained_ids.insert(output);
                        plan.retained.push(RetainedDisplayOutput {
                            output,
                            observation: item.clone(),
                        });
                    }
                    continue;
                }
            }

            plan.new_outputs.push(NewDisplayOutput {
                observation: item.clone(),
            });
        }

        for output in registry.iter() {
            let device_has_unresolved_connector = plan.unresolved.iter().any(|item| {
                let (device, _) = match item {
                    UnresolvedDisplayConnector::MissingIdentity { device, connector }
                    | UnresolvedDisplayConnector::IdentityNeedsReview { device, connector }
                    | UnresolvedDisplayConnector::IdentityAmbiguous { device, connector }
                    | UnresolvedDisplayConnector::MissingCrtcAssignment { device, connector } => {
                        (device, connector)
                    }
                };
                *device == output.device()
            });
            if active_devices.contains(&output.device())
                && !retained_ids.contains(&output.id())
                && !device_has_unresolved_connector
            {
                plan.missing_outputs.push(MissingDisplayOutput {
                    output: output.id(),
                });
            }
        }

        plan.retained.sort_by_key(|item| item.output);
        plan.new_outputs
            .sort_by_key(|item| (item.observation.device, item.observation.connector));
        plan.missing_outputs.sort_by_key(|item| item.output);
        plan.unresolved.sort_by_key(|item| match item {
            UnresolvedDisplayConnector::MissingIdentity { device, connector }
            | UnresolvedDisplayConnector::IdentityNeedsReview { device, connector }
            | UnresolvedDisplayConnector::IdentityAmbiguous { device, connector }
            | UnresolvedDisplayConnector::MissingCrtcAssignment { device, connector } => {
                (*device, *connector)
            }
        });
        Ok(plan)
    }
}

#[cfg(test)]
#[path = "../tests/unit/topology_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/unit/topology_snapshot_adapter_tests.rs"]
mod snapshot_adapter_tests;
