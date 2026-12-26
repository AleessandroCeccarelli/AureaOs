// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure multi-device Display topology reconciliation.
//!
//! This module consumes completed, data-only DRM observations. It never scans
//! devices, selects a CRTC, mutates KMS state, registers outputs or retires them.

use aurea_desktop_api::display::{DisplayIdentityEvidence, DisplayIdentityMatch};
use aurea_drm::{DrmConnectorId, DrmConnectorStatus, DrmCrtcId, DrmDeviceIdentity};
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

/// Complete observation set for one reconciliation pass.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DisplayTopologyObservation {
    /// Device identities for which a complete scan finished, including devices
    /// that currently report zero connectors.
    pub observed_devices: Vec<DrmDeviceIdentity>,
    pub connectors: Vec<DisplayConnectorObservation>,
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
    DuplicateDeviceConnector {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    DuplicateAssignedCrtc {
        device: DrmDeviceIdentity,
        crtc: DrmCrtcId,
    },
    MissingActiveDeviceObservation(DrmDeviceIdentity),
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
        let mut seen_crtcs = HashSet::new();

        for item in &observation.connectors {
            if !seen_connectors.insert((item.device, item.connector)) {
                return Err(DisplayTopologyError::DuplicateDeviceConnector {
                    device: item.device,
                    connector: item.connector,
                });
            }
            if item.status == DrmConnectorStatus::Connected {
                if let Some(crtc) = item.assigned_crtc {
                    if !seen_crtcs.insert((item.device, crtc)) {
                        return Err(DisplayTopologyError::DuplicateAssignedCrtc {
                            device: item.device,
                            crtc,
                        });
                    }
                }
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
            if active_devices.contains(&output.device()) && !retained_ids.contains(&output.id()) {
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
