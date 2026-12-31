// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_compositor::service::CompositorSourceControl;
use aurea_drm::DrmDeviceIdentity;

use super::outcome::DisplayOwnerReconciliationOutcome;
use super::plan::DisplayOwnerReconciliationPlan;
use super::super::multi_device_admission::{DisplayDeviceAdmissionPlan, DisplayMultiDeviceAdmissionManager};
use super::super::ownership::{DisplayDeviceOwnerRegistry, DisplayOwnerRegistryManager};
use super::super::owner::DisplayDeviceOwner;
use super::super::super::session::SessionOwner;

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
        if !plan.owners_to_teardown.is_empty() {
            return DisplayOwnerReconciliationOutcome {
                blocked_by_teardown: plan.owners_to_teardown.clone(),
                registered_owners: Vec::new(),
                admission_failure: None,
                rollback_failures: Vec::new(),
                unregistered_owners: Vec::new(),
            };
        }

        let primary = plan.primary.filter(|identity| {
            plan.candidates_to_admit
                .first()
                .is_some_and(|candidate| candidate.identity() == *identity)
        });
        let admission_plan = DisplayDeviceAdmissionPlan::new(
            primary,
            plan.candidates_to_admit.clone(),
        );
        let mut admission = DisplayMultiDeviceAdmissionManager::execute(
            &admission_plan,
            control,
            session,
        );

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
            registered_owners,
            admission_failure: admission.admission_failure,
            rollback_failures: admission.rollback_failures,
            unregistered_owners,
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
