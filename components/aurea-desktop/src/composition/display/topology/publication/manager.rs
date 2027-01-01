// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Publishes the additions partition of one complete global topology plan.

use std::{collections::HashSet, io};

use aurea_display::{DisplayOutputRegistry, DisplayTopologyInput};
use aurea_drm::DrmDeviceIdentity;

use super::super::super::owner::DisplayDeviceOwner;
use super::outcome::{DisplayTopologyPublicationCommit, DisplayTopologyPublicationError};

use super::super::manager::DisplayTopologyDevicePlans;

/// Publishes every device's additions partition under one exclusive registry
/// mutation borrow. Per-device Display/KMS transactions remain independent:
/// if a later device fails, earlier committed outputs are returned in the
/// error and remain published. The caller must stop and reconcile from a new
/// complete observation; it must not attempt registry-only rollback.
pub(crate) fn publish_complete_topology_additions(
    registry: &mut DisplayOutputRegistry,
    topology: &DisplayTopologyInput,
    plans: &DisplayTopologyDevicePlans,
    owners: &[&DisplayDeviceOwner],
) -> Result<Vec<DisplayTopologyPublicationCommit>, DisplayTopologyPublicationError> {
    if plans.source_input != *topology {
        if let Some(device) = plans
            .devices
            .first()
            .map(|(device, _)| *device)
            .or_else(|| owners.first().map(|owner| owner.identity()))
        {
            return Err(validation_error(
                device,
                "publication input differs from the exact input used to prepare the route plans",
            ));
        }
        // An empty owner/plan set cannot publish anything.
        return Ok(Vec::new());
    }

    let mut owner_ids = HashSet::with_capacity(owners.len());
    for owner in owners {
        let device = owner.identity();
        if !owner_ids.insert(device) {
            return Err(validation_error(
                device,
                "duplicate Display device owner in publication batch",
            ));
        }
    }

    let mut plan_ids = HashSet::with_capacity(plans.devices.len());
    for (device, plan) in &plans.devices {
        if !plan_ids.insert(*device) {
            return Err(validation_error(
                *device,
                "duplicate device plan in publication batch",
            ));
        }
        if plan.device_scope() != Some(*device) {
            return Err(validation_error(
                *device,
                "device plan scope does not match its publication key",
            ));
        }
        if !owner_ids.contains(device) {
            return Err(validation_error(
                *device,
                "publication plan has no matching active device owner",
            ));
        }
    }
    if let Some(device) = owner_ids.difference(&plan_ids).next() {
        return Err(validation_error(
            *device,
            "active device owner has no corresponding complete topology plan",
        ));
    }

    // Preflight every device's topology-to-registration conversion before
    // the first registry/KMS mutation. A malformed later partition must not
    // be discovered only after an earlier GPU has already committed.
    for (device, plan) in &plans.devices {
        if plan.additions.is_empty() {
            continue;
        }
        topology
            .registrations_for_transition_device(plan, *device)
            .map_err(|error| {
                validation_error(
                    *device,
                    format!("topology registration preflight failed: {error}"),
                )
            })?;
    }

    let mut committed = Vec::new();
    for (device, plan) in &plans.devices {
        if plan.additions.is_empty() {
            continue;
        }
        let owner = owners
            .iter()
            .copied()
            .find(|owner| owner.identity() == *device)
            .expect("owner coverage validated before publication");

        match owner.publish_topology_additions(registry, topology, plan) {
            Ok(outputs) => committed.push(DisplayTopologyPublicationCommit {
                device: *device,
                outputs,
            }),
            Err(source) => {
                return Err(DisplayTopologyPublicationError {
                    failed_device: *device,
                    source,
                    committed,
                });
            }
        }
    }

    Ok(committed)
}

fn validation_error(
    device: DrmDeviceIdentity,
    message: impl Into<String>,
) -> DisplayTopologyPublicationError {
    DisplayTopologyPublicationError {
        failed_device: device,
        source: io::Error::new(io::ErrorKind::InvalidInput, message.into()),
        committed: Vec::new(),
    }
}
