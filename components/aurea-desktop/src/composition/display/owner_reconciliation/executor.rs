// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_compositor::service::CompositorSourceControl;
use aurea_drm::DrmDeviceIdentity;

use super::super::super::session::SessionOwner;
use super::super::multi_device_admission::{
    DisplayDeviceAdmissionPlan, DisplayMultiDeviceAdmissionManager,
};
use super::super::owner::DisplayDeviceOwner;
use super::super::ownership::{DisplayDeviceOwnerRegistry, DisplayOwnerRegistryManager};
use super::super::topology::{
    DisplayTopologyDisableDeviceOutcome, DisplayTopologyDisableResolutionBatch,
    DisplayTopologyOwner,
};
use super::outcome::DisplayOwnerReconciliationOutcome;
use super::plan::DisplayOwnerReconciliationPlan;

/// Executes only the admission phase of a prepared reconciliation.
/// Teardown identities are a hard barrier: no new device is opened until the
/// caller has completed their scanout retirement and owner shutdown.
pub(crate) struct DisplayOwnerReconciliationExecutor;

impl DisplayOwnerReconciliationExecutor {
    pub(crate) fn execute_admission<State: 'static>(
        plan: &DisplayOwnerReconciliationPlan,
        registry: &mut DisplayDeviceOwnerRegistry,
        control: &CompositorSourceControl<State>,
        session: &SessionOwner,
    ) -> DisplayOwnerReconciliationOutcome {
        let still_registered = plan
            .owners_to_teardown
            .iter()
            .copied()
            .filter(|identity| registry.contains(*identity))
            .collect::<Vec<_>>();
        if !still_registered.is_empty() {
            return DisplayOwnerReconciliationOutcome {
                blocked_by_teardown: still_registered,
                teardown_targets: plan.owners_to_teardown.clone(),
                registered_owners: Vec::new(),
                admission_failure: None,
                rollback_failures: Vec::new(),
                unregistered_owners: Vec::new(),
                teardown_report: None,
                shutdown_failures: Vec::new(),
                shutdown_completed: Vec::new(),
                teardown_error: None,
            };
        }

        let primary = plan.primary.filter(|identity| {
            plan.candidates_to_admit
                .first()
                .is_some_and(|candidate| candidate.identity() == *identity)
        });
        let admission_plan =
            DisplayDeviceAdmissionPlan::new(primary, plan.candidates_to_admit.clone());
        let mut admission =
            DisplayMultiDeviceAdmissionManager::execute(&admission_plan, control, session);

        let mut registered_owners = Vec::new();
        let mut unregistered_owners = Vec::new();
        for owner in admission.owners {
            let identity: DrmDeviceIdentity = owner.identity();
            match DisplayOwnerRegistryManager::retain(registry, owner) {
                Ok(()) => registered_owners.push(identity),
                Err((_, owner)) => unregistered_owners.push(owner),
            }
        }
        DisplayOwnerReconciliationOutcome {
            blocked_by_teardown: Vec::new(),
            teardown_targets: Vec::new(),
            registered_owners,
            admission_failure: admission.admission_failure,
            rollback_failures: admission.rollback_failures,
            unregistered_owners,
            teardown_report: None,
            shutdown_failures: Vec::new(),
            shutdown_completed: Vec::new(),
            teardown_error: None,
        }
    }

    /// Retires every published output for the plan's obsolete owners before
    /// attempting owner shutdown. A failed physical detach or pending resource
    /// retirement is a hard barrier: no owner is closed and admission remains
    /// blocked. Shutdown then proceeds in the plan's reverse admission order.
    pub(crate) fn execute_teardown<State: 'static>(
        plan: &DisplayOwnerReconciliationPlan,
        registry: &mut DisplayDeviceOwnerRegistry,
        topology: &mut DisplayTopologyOwner,
        control: &CompositorSourceControl<State>,
        session: &SessionOwner,
    ) -> DisplayOwnerReconciliationOutcome {
        let mut outputs_by_device = Vec::new();
        for identity in &plan.owners_to_teardown {
            let outputs = topology
                .outputs_for_device(*identity)
                .into_iter()
                .map(|output| (output.id(), output.generation()))
                .collect::<Vec<_>>();
            if !outputs.is_empty() {
                outputs_by_device.push((*identity, outputs));
            }
        }

        let owner_refs = DisplayOwnerRegistryManager::owner_refs(registry);
        let mut source_discovery = Vec::with_capacity(plan.owners_to_teardown.len());
        for identity in &plan.owners_to_teardown {
            let Some(owner) = owner_refs
                .iter()
                .find(|owner| owner.identity() == *identity)
            else {
                return DisplayOwnerReconciliationOutcome {
                    blocked_by_teardown: plan.owners_to_teardown.clone(),
                    teardown_targets: plan.owners_to_teardown.clone(),
                    registered_owners: Vec::new(),
                    admission_failure: None,
                    rollback_failures: Vec::new(),
                    unregistered_owners: Vec::new(),
                    teardown_report: None,
                    shutdown_failures: Vec::new(),
                    shutdown_completed: Vec::new(),
                    teardown_error: Some(format!(
                        "Display owner {identity} is missing during teardown provenance capture"
                    )),
                };
            };
            let stage = match owner.discover_topology_stage() {
                Ok(stage) => stage,
                Err(error) => {
                    return DisplayOwnerReconciliationOutcome {
                        blocked_by_teardown: plan.owners_to_teardown.clone(),
                        teardown_targets: plan.owners_to_teardown.clone(),
                        registered_owners: Vec::new(),
                        admission_failure: None,
                        rollback_failures: Vec::new(),
                        unregistered_owners: Vec::new(),
                        teardown_report: None,
                        shutdown_failures: Vec::new(),
                        shutdown_completed: Vec::new(),
                        teardown_error: Some(format!(
                            "unable to capture teardown discovery provenance for {identity}: {error}"
                        )),
                    };
                }
            };
            source_discovery.push((
                *identity,
                stage.generation,
                stage.snapshot.discovery_revision(),
            ));
        }

        let resolution = DisplayTopologyDisableResolutionBatch {
            source_registry_revision: topology.registry().revision(),
            outputs_by_device,
            source_discovery,
            already_unpublished: Vec::new(),
        };
        let teardown_report =
            match topology.execute_disable_resolution_batch(&owner_refs, &resolution) {
                Ok(report) => report,
                Err(error) => {
                    return DisplayOwnerReconciliationOutcome {
                        blocked_by_teardown: plan.owners_to_teardown.clone(),
                        teardown_targets: plan.owners_to_teardown.clone(),
                        registered_owners: Vec::new(),
                        admission_failure: None,
                        rollback_failures: Vec::new(),
                        unregistered_owners: Vec::new(),
                        teardown_report: None,
                        shutdown_failures: Vec::new(),
                        shutdown_completed: Vec::new(),
                        teardown_error: Some(error.to_string()),
                    };
                }
            };

        let teardown_blocked = teardown_report.outcomes.iter().any(|(_, outcome)| {
            !matches!(
                outcome,
                DisplayTopologyDisableDeviceOutcome::Completed { .. }
            )
        });
        if teardown_blocked {
            return DisplayOwnerReconciliationOutcome {
                blocked_by_teardown: plan.owners_to_teardown.clone(),
                teardown_targets: plan.owners_to_teardown.clone(),
                registered_owners: Vec::new(),
                admission_failure: None,
                rollback_failures: Vec::new(),
                unregistered_owners: Vec::new(),
                teardown_report: Some(teardown_report),
                shutdown_failures: Vec::new(),
                shutdown_completed: Vec::new(),
                teardown_error: None,
            };
        }

        let mut shutdown_failures = Vec::new();
        let mut shutdown_completed = Vec::new();
        for identity in &plan.owners_to_teardown {
            let shutdown_result = match registry.get_mut(*identity) {
                Some(owner) => owner.shutdown(control, session),
                None => {
                    shutdown_failures
                        .push((*identity, "owner disappeared before shutdown".to_owned()));
                    continue;
                }
            };
            match shutdown_result {
                Ok(()) => {
                    let _ = registry.remove_closed(*identity);
                    shutdown_completed.push(*identity);
                }
                Err(error) => shutdown_failures.push((*identity, error.to_string())),
            }
        }

        let remaining = plan
            .owners_to_teardown
            .iter()
            .copied()
            .filter(|identity| registry.contains(*identity))
            .collect::<Vec<_>>();
        DisplayOwnerReconciliationOutcome {
            blocked_by_teardown: remaining,
            teardown_targets: plan.owners_to_teardown.clone(),
            registered_owners: Vec::new(),
            admission_failure: None,
            rollback_failures: Vec::new(),
            unregistered_owners: Vec::new(),
            teardown_report: Some(teardown_report),
            shutdown_failures,
            shutdown_completed,
            teardown_error: None,
        }
    }

    /// Resumes only detached-resource retirement recorded as pending by a
    /// previous teardown attempt. Completed device groups are never replayed.
    /// A physical-disable failure remains blocked and requires a fresh
    /// reconciliation plan before another disable attempt may be considered.
    pub(crate) fn retry_pending_teardown<State: 'static>(
        plan: &DisplayOwnerReconciliationPlan,
        registry: &mut DisplayDeviceOwnerRegistry,
        topology: &mut DisplayTopologyOwner,
        control: &CompositorSourceControl<State>,
        session: &SessionOwner,
        previous: DisplayOwnerReconciliationOutcome,
    ) -> DisplayOwnerReconciliationOutcome {
        let mut shutdown_completed = previous.shutdown_completed;
        let previous_targets = previous.teardown_targets;
        let Some(previous_report) = previous.teardown_report else {
            return DisplayOwnerReconciliationOutcome {
                blocked_by_teardown: plan.owners_to_teardown.clone(),
                teardown_targets: plan.owners_to_teardown.clone(),
                registered_owners: Vec::new(),
                admission_failure: None,
                rollback_failures: Vec::new(),
                unregistered_owners: Vec::new(),
                teardown_report: None,
                shutdown_failures: Vec::new(),
                shutdown_completed,
                teardown_error: Some(
                    "previous teardown outcome did not contain a recovery report".to_owned(),
                ),
            };
        };
        let report_matches_plan = previous_targets == plan.owners_to_teardown
            && previous_report
                .outcomes
                .iter()
                .all(|(identity, _)| plan.owners_to_teardown.contains(identity))
            && shutdown_completed
                .iter()
                .all(|identity| plan.owners_to_teardown.contains(identity));
        if !report_matches_plan {
            return DisplayOwnerReconciliationOutcome {
                blocked_by_teardown: plan.owners_to_teardown.clone(),
                teardown_targets: plan.owners_to_teardown.clone(),
                registered_owners: Vec::new(),
                admission_failure: None,
                rollback_failures: Vec::new(),
                unregistered_owners: Vec::new(),
                teardown_report: Some(previous_report),
                shutdown_failures: Vec::new(),
                shutdown_completed,
                teardown_error: Some(
                    "previous teardown outcome does not match the current reconciliation plan"
                        .to_owned(),
                ),
            };
        }

        let retry_fallback = previous_report.clone();
        let owner_refs = DisplayOwnerRegistryManager::owner_refs(registry);
        let report =
            match topology.retry_disable_resolution_retirements(&owner_refs, previous_report) {
                Ok(report) => report,
                Err(error) => {
                    return DisplayOwnerReconciliationOutcome {
                        blocked_by_teardown: plan.owners_to_teardown.clone(),
                        teardown_targets: plan.owners_to_teardown.clone(),
                        registered_owners: Vec::new(),
                        admission_failure: None,
                        rollback_failures: Vec::new(),
                        unregistered_owners: Vec::new(),
                        teardown_report: Some(retry_fallback),
                        shutdown_failures: Vec::new(),
                        shutdown_completed,
                        teardown_error: Some(error.to_string()),
                    };
                }
            };

        let blocked = report.outcomes.iter().any(|(_, outcome)| {
            !matches!(
                outcome,
                DisplayTopologyDisableDeviceOutcome::Completed { .. }
            )
        });
        if blocked {
            return DisplayOwnerReconciliationOutcome {
                blocked_by_teardown: plan.owners_to_teardown.clone(),
                teardown_targets: plan.owners_to_teardown.clone(),
                registered_owners: Vec::new(),
                admission_failure: None,
                rollback_failures: Vec::new(),
                unregistered_owners: Vec::new(),
                teardown_report: Some(report),
                shutdown_failures: Vec::new(),
                shutdown_completed,
                teardown_error: None,
            };
        }

        let mut shutdown_failures = Vec::new();
        for identity in &plan.owners_to_teardown {
            if shutdown_completed.contains(identity) {
                continue;
            }
            let result = match registry.get_mut(*identity) {
                Some(owner) => owner.shutdown(control, session),
                None => {
                    shutdown_failures
                        .push((*identity, "owner disappeared before shutdown".to_owned()));
                    continue;
                }
            };
            match result {
                Ok(()) => {
                    let _ = registry.remove_closed(*identity);
                    shutdown_completed.push(*identity);
                }
                Err(error) => shutdown_failures.push((*identity, error.to_string())),
            }
        }
        let remaining = plan
            .owners_to_teardown
            .iter()
            .copied()
            .filter(|identity| registry.contains(*identity))
            .collect::<Vec<_>>();
        DisplayOwnerReconciliationOutcome {
            blocked_by_teardown: remaining,
            teardown_targets: plan.owners_to_teardown.clone(),
            registered_owners: Vec::new(),
            admission_failure: None,
            rollback_failures: Vec::new(),
            unregistered_owners: Vec::new(),
            teardown_report: Some(report),
            shutdown_failures,
            shutdown_completed,
            teardown_error: None,
        }
    }

    /// Retains any owner whose registry insertion was rejected. This method
    /// transfers no ownership and exists to make the recovery obligation
    /// explicit at the caller boundary.
    pub(crate) fn take_unregistered_owners(
        outcome: &mut DisplayOwnerReconciliationOutcome,
    ) -> Vec<DisplayDeviceOwner> {
        std::mem::take(&mut outcome.unregistered_owners)
    }
}
