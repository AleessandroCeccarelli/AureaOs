// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates per-device admission and rollback before any KMS submission.

use std::{collections::HashSet, error::Error, fmt};

use aurea_display::{DisplayOutputRegistry, DisplayTopologyInput, DisplayTransitionIdentity};
use aurea_drm::DrmDeviceIdentity;

use super::super::DisplayDeviceOwner;
use super::manager::DisplayTopologyDevicePlans;
use super::observation::DisplayTopologyAdmissionError;

/// Aborts all admitted transitions in reverse order and preserves every failure.
pub(crate) fn rollback_admitted_transitions(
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

/// One transition admitted to a device slot.
pub(crate) struct AdmittedDisplayDeviceTransition {
    pub(crate) device: DrmDeviceIdentity,
    pub(crate) identity: DisplayTransitionIdentity,
}

/// A failure to coordinate the complete set of device-scoped plans.
#[derive(Debug)]
pub(crate) enum DisplayTopologyAdmissionBatchError {
    MismatchedTopologyInput,
    StaleRegistryRevision {
        expected: u64,
        actual: u64,
    },
    DuplicateOwner(DrmDeviceIdentity),
    DuplicatePlan(DrmDeviceIdentity),
    WrongPlanScope {
        expected: DrmDeviceIdentity,
        actual: Option<DrmDeviceIdentity>,
    },
    MissingOwner(DrmDeviceIdentity),
    UnknownOwner(DrmDeviceIdentity),
    Admission {
        device: DrmDeviceIdentity,
        source: DisplayTopologyAdmissionError,
        rollback_failures: Vec<(DrmDeviceIdentity, DisplayTopologyAdmissionError)>,
    },
}

impl fmt::Display for DisplayTopologyAdmissionBatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MismatchedTopologyInput => f.write_str(
                "transition plans do not belong to the supplied complete topology input",
            ),
            Self::StaleRegistryRevision { expected, actual } => write!(
                f,
                "transition plan was prepared at output registry revision {expected}, current revision is {actual}"
            ),
            Self::DuplicateOwner(device) => {
                write!(f, "Display owner {device} was supplied more than once")
            }
            Self::DuplicatePlan(device) => write!(
                f,
                "topology contains more than one plan for device {device}"
            ),
            Self::WrongPlanScope { expected, actual } => {
                write!(f, "plan keyed to {expected} carries scope {actual:?}")
            }
            Self::MissingOwner(device) => write!(
                f,
                "topology plan has no matching Display owner for {device}"
            ),
            Self::UnknownOwner(device) => write!(
                f,
                "Display owner {device} has no corresponding topology plan"
            ),
            Self::Admission {
                device,
                source,
                rollback_failures,
            } => {
                write!(f, "transition admission failed for {device}: {source}")?;
                if !rollback_failures.is_empty() {
                    write!(
                        f,
                        "; {} earlier admission(s) could not be rolled back",
                        rollback_failures.len()
                    )?;
                }
                Ok(())
            }
        }
    }
}

impl Error for DisplayTopologyAdmissionBatchError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Admission { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Admits every changed device plan, or rolls back all earlier admissions.
///
/// Plans containing only unchanged routes or unresolved observations do not
/// occupy a transition slot. This method never prepares resources or submits KMS.
pub(crate) fn admit_complete_device_plans(
    plans: DisplayTopologyDevicePlans,
    topology: &DisplayTopologyInput,
    registry: &DisplayOutputRegistry,
    owners: &[&DisplayDeviceOwner],
) -> Result<Vec<AdmittedDisplayDeviceTransition>, DisplayTopologyAdmissionBatchError> {
    if plans.source_input != *topology {
        return Err(DisplayTopologyAdmissionBatchError::MismatchedTopologyInput);
    }
    let actual_revision = registry.revision();
    if plans.source_registry_revision != actual_revision {
        return Err(DisplayTopologyAdmissionBatchError::StaleRegistryRevision {
            expected: plans.source_registry_revision,
            actual: actual_revision,
        });
    }

    let mut owner_ids = HashSet::with_capacity(owners.len());
    for owner in owners {
        let device = owner.identity();
        if !owner_ids.insert(device) {
            return Err(DisplayTopologyAdmissionBatchError::DuplicateOwner(device));
        }
    }

    let mut plan_ids = HashSet::with_capacity(plans.devices.len());
    for (device, plan) in &plans.devices {
        if !plan_ids.insert(*device) {
            return Err(DisplayTopologyAdmissionBatchError::DuplicatePlan(*device));
        }
        if plan.device_scope() != Some(*device) {
            return Err(DisplayTopologyAdmissionBatchError::WrongPlanScope {
                expected: *device,
                actual: plan.device_scope(),
            });
        }
        if !owner_ids.contains(device) {
            return Err(DisplayTopologyAdmissionBatchError::MissingOwner(*device));
        }
    }
    if let Some(device) = owner_ids.difference(&plan_ids).next() {
        return Err(DisplayTopologyAdmissionBatchError::UnknownOwner(*device));
    }

    let mut admitted: Vec<(&DisplayDeviceOwner, AdmittedDisplayDeviceTransition)> =
        Vec::with_capacity(plans.devices.len());

    for (device, plan) in plans.devices {
        let owner = owners
            .iter()
            .copied()
            .find(|owner| owner.identity() == device)
            .ok_or(DisplayTopologyAdmissionBatchError::MissingOwner(device))?;

        // A no-op partition must not reserve a slot and block future changes.
        if plan.additions.is_empty() && plan.reconfigurations.is_empty() && plan.removals.is_empty()
        {
            continue;
        }

        match owner.admit_topology_transition(plan) {
            Ok(identity) => {
                admitted.push((owner, AdmittedDisplayDeviceTransition { device, identity }))
            }
            Err(source) => {
                let mut rollback_failures = Vec::new();
                for (admitted_owner, transition) in admitted.drain(..).rev() {
                    if let Err(error) =
                        admitted_owner.abort_unsubmitted_topology_transition(transition.identity)
                    {
                        rollback_failures.push((transition.device, error));
                    }
                }
                return Err(DisplayTopologyAdmissionBatchError::Admission {
                    device,
                    source,
                    rollback_failures,
                });
            }
        }
    }

    Ok(admitted
        .into_iter()
        .map(|(_, transition)| transition)
        .collect())
}
