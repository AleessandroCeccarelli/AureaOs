// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure multi-device Display topology reconciliation.
//!
//! This module consumes completed, data-only DRM observations. It never scans
//! devices, selects a CRTC, mutates KMS state, registers outputs or retires them.

use aurea_desktop_api::display::{DisplayIdentityEvidence, DisplayIdentityMatch};
use aurea_drm::{
    DrmConnectorId, DrmConnectorStatus, DrmCrtcId, DrmDeviceIdentity, DrmResourceSnapshot,
};
use std::collections::HashMap;
use crate::{DisplayOutputId, DisplayOutputRegistry};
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
                if !scan.resources.connectors().iter().any(|item| item.connector() == *connector) {
                    return Err(DisplayTopologyError::EvidenceForUnknownConnector {
                        device: scan.device,
                        connector: *connector,
                    });
                }
            }
            for connector in scan.crtc_assignments.keys() {
                let Some(resource) = scan.resources.connectors().iter()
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
        Ok(Self { observed_devices, connectors })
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
    EvidenceForUnknownConnector { device: DrmDeviceIdentity, connector: DrmConnectorId },
    AssignmentForUnknownConnector { device: DrmDeviceIdentity, connector: DrmConnectorId },
    AssignmentForDisconnectedConnector { device: DrmDeviceIdentity, connector: DrmConnectorId },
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
                return Err(DisplayTopologyError::MissingActiveDeviceObservation(*device));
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
                return Err(DisplayTopologyError::MissingActiveDeviceObservation(*device));
            }
        }

        let mut plan = Self::default();
        let mut retained_ids = HashSet::new();

        for item in observation.connectors.iter().filter(|item| {
            item.status == DrmConnectorStatus::Connected
        }) {
            let Some(identity) = item.identity.as_ref() else {
                plan.unresolved.push(UnresolvedDisplayConnector::MissingIdentity {
                    device: item.device,
                    connector: item.connector,
                });
                continue;
            };

            let output_id = match registry.resolve_physical_identity(identity) {
                DisplayIdentityMatch::Unique(id) => DisplayOutputId::from_raw(id.0),
                DisplayIdentityMatch::Ambiguous => {
                    plan.unresolved.push(UnresolvedDisplayConnector::IdentityAmbiguous {
                        device: item.device,
                        connector: item.connector,
                    });
                    continue;
                }
                DisplayIdentityMatch::NeedsReview => {
                    plan.unresolved.push(UnresolvedDisplayConnector::IdentityNeedsReview {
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
                plan.unresolved.push(UnresolvedDisplayConnector::MissingCrtcAssignment {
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
                    | UnresolvedDisplayConnector::MissingCrtcAssignment { device, connector } => (device, connector),
                };
                *device == output.device()
            });
            if active_devices.contains(&output.device())
                && !retained_ids.contains(&output.id())
                && !device_has_unresolved_connector
            {
                plan.missing_outputs.push(MissingDisplayOutput { output: output.id() });
            }
        }

        plan.retained.sort_by_key(|item| item.output);
        plan.new_outputs.sort_by_key(|item| (item.observation.device, item.observation.connector));
        plan.missing_outputs.sort_by_key(|item| item.output);
        plan.unresolved.sort_by_key(|item| match item {
            UnresolvedDisplayConnector::MissingIdentity { device, connector }
            | UnresolvedDisplayConnector::IdentityNeedsReview { device, connector }
            | UnresolvedDisplayConnector::IdentityAmbiguous { device, connector }
            | UnresolvedDisplayConnector::MissingCrtcAssignment { device, connector } => (*device, *connector),
        });
        Ok(plan)
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DisplayDeviceRuntime, DisplayOutputRegistry};

    fn identity(path: &str, serial: &str) -> DisplayIdentityEvidence {
        DisplayIdentityEvidence::new(path, *b"ACM", 0x1234, Some(serial.to_owned()))
            .expect("valid identity")
    }

    fn device(raw: u64) -> DisplayDeviceRuntime {
        let identity = DrmDeviceIdentity::from_device_number(raw).unwrap();
        let mut runtime = DisplayDeviceRuntime::new(identity);
        runtime.activate_after_session_open().unwrap();
        runtime
    }

    #[test]
    fn complete_scan_can_represent_a_device_with_no_connectors() {
        let registry = DisplayOutputRegistry::new();
        let device_id = DrmDeviceIdentity::from_device_number(0x10).unwrap();
        let observation = DisplayTopologyObservation {
            observed_devices: vec![device_id],
            connectors: Vec::new(),
        };
        let plan = DisplayTopologyPlan::reconcile(&registry, &observation, &[device_id]).unwrap();
        assert!(plan.new_outputs.is_empty());
        assert!(plan.missing_outputs.is_empty());
    }

    #[test]
    fn duplicate_connector_observations_reject_the_entire_plan() {
        let registry = DisplayOutputRegistry::new();
        let device_id = DrmDeviceIdentity::from_device_number(0x11).unwrap();
        let connector = DrmConnectorId::new(4);
        let item = DisplayConnectorObservation {
            device: device_id,
            connector,
            status: DrmConnectorStatus::Connected,
            identity: Some(identity("/sys/gpu0#DP-1", "UNIT-4")),
            assigned_crtc: Some(DrmCrtcId::new(2)),
        };
        let observation = DisplayTopologyObservation {
            observed_devices: vec![device_id],
            connectors: vec![item.clone(), item],
        };
        assert_eq!(
            DisplayTopologyPlan::reconcile(&registry, &observation, &[device_id]),
            Err(DisplayTopologyError::DuplicateDeviceConnector { device: device_id, connector }),
        );
    }

    #[test]
    fn known_physical_output_is_not_marked_missing_without_crtc_assignment() {
        let mut registry = DisplayOutputRegistry::new();
        let device_id = DrmDeviceIdentity::from_device_number(0x12).unwrap();
        let mut runtime = device(0x12);
        let evidence = identity("/sys/gpu0#DP-1", "UNIT-5");
        let output = runtime.register_output(
            &mut registry,
            DrmConnectorId::new(5),
            DrmCrtcId::new(3),
            evidence.clone(),
        ).unwrap();
        let observation = DisplayTopologyObservation {
            observed_devices: vec![device_id],
            connectors: vec![DisplayConnectorObservation {
                device: device_id,
                connector: DrmConnectorId::new(5),
                status: DrmConnectorStatus::Connected,
                identity: Some(evidence),
                assigned_crtc: None,
            }],
        };
        let plan = DisplayTopologyPlan::reconcile(&registry, &observation, &[device_id]).unwrap();
        assert!(plan.missing_outputs.is_empty());
        assert_eq!(plan.unresolved, vec![UnresolvedDisplayConnector::MissingCrtcAssignment {
            device: device_id,
            connector: DrmConnectorId::new(5),
        }]);
        assert_eq!(plan.retained.len(), 0);
        assert_eq!(registry.get(output.id()).unwrap().id(), output.id());
    }

    #[test]
    fn disconnected_observation_becomes_candidate_not_immediate_retirement() {
        let mut registry = DisplayOutputRegistry::new();
        let mut runtime = device(0x13);
        let device_id = runtime.identity();
        let output = runtime.register_output(
            &mut registry,
            DrmConnectorId::new(6),
            DrmCrtcId::new(4),
            identity("/sys/gpu0#DP-2", "UNIT-6"),
        ).unwrap();
        let observation = DisplayTopologyObservation {
            observed_devices: vec![device_id],
            connectors: vec![DisplayConnectorObservation {
                device: device_id,
                connector: DrmConnectorId::new(6),
                status: DrmConnectorStatus::Disconnected,
                identity: None,
                assigned_crtc: None,
            }],
        };
        let plan = DisplayTopologyPlan::reconcile(&registry, &observation, &[device_id]).unwrap();
        assert_eq!(plan.missing_outputs, vec![MissingDisplayOutput { output: output.id() }]);
        assert!(registry.get(output.id()).is_some());
    }
}


#[cfg(test)]
mod snapshot_adapter_tests {
    use super::*;
    use aurea_drm::{DrmConnectorResources, DrmDisplayMode};

    fn mode() -> aurea_drm::DrmDisplayMode {
        DrmDisplayMode::new(1920, 1080, 60_000, 148_500, 2200, 1125, 0).unwrap()
    }

    #[test]
    fn joins_snapshot_identity_and_kms_assignment_without_guessing() {
        let device = DrmDeviceIdentity::from_device_number(0x44).unwrap();
        let connector = DrmConnectorId::new(7);
        let resources = DrmResourceSnapshot::new(
            vec![DrmConnectorResources::new(
                connector,
                DrmConnectorStatus::Connected,
                vec![2],
                vec![mode()],
                None,
            )],
            vec![DrmCrtcId::new(2)],
            Vec::new(),
        );
        let mut identity_evidence = HashMap::new();
        identity_evidence.insert(
            connector,
            DisplayIdentityEvidence::new(
                "/sys/devices/pci0000:00/0000:00:02.0/drm/card0-DP-1",
                *b"ACM",
                0x1234,
                Some("UNIT-7".to_owned()),
            ).unwrap(),
        );
        let mut crtc_assignments = HashMap::new();
        crtc_assignments.insert(connector, DrmCrtcId::new(2));

        let observation = DisplayTopologyObservation::from_device_scans(&[
            DisplayDeviceResourceObservation {
                device,
                resources,
                identity_evidence,
                crtc_assignments,
            },
        ]).unwrap();

        assert_eq!(observation.observed_devices, vec![device]);
        assert_eq!(observation.connectors.len(), 1);
        assert_eq!(observation.connectors[0].connector, connector);
        assert_eq!(observation.connectors[0].assigned_crtc, Some(DrmCrtcId::new(2)));
        assert!(observation.connectors[0].identity.as_ref().unwrap().has_unit_serial());
    }

    #[test]
    fn assignment_for_disconnected_connector_is_rejected() {
        let device = DrmDeviceIdentity::from_device_number(0x45).unwrap();
        let connector = DrmConnectorId::new(8);
        let resources = DrmResourceSnapshot::new(
            vec![DrmConnectorResources::new(
                connector,
                DrmConnectorStatus::Disconnected,
                Vec::new(),
                Vec::new(),
                None,
            )],
            vec![DrmCrtcId::new(3)],
            Vec::new(),
        );
        let mut crtc_assignments = HashMap::new();
        crtc_assignments.insert(connector, DrmCrtcId::new(3));
        let result = DisplayTopologyObservation::from_device_scans(&[
            DisplayDeviceResourceObservation {
                device,
                resources,
                identity_evidence: HashMap::new(),
                crtc_assignments,
            },
        ]);
        assert_eq!(
            result,
            Err(DisplayTopologyError::AssignmentForDisconnectedConnector { device, connector }),
        );
    }
}
