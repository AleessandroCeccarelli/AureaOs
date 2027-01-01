// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_compositor::service::CompositorSourceControl;

use super::super::super::session::SessionOwner;
use super::super::ownership::DisplayDeviceOwnerRegistry;
use super::super::topology::DisplayTopologyOwner;
use super::executor::DisplayOwnerReconciliationExecutor;
use super::outcome::DisplayOwnerReconciliationOutcome;
use super::plan::DisplayOwnerReconciliationPlan;

/// Worker-retainable, process-local recovery state for one exact Display
/// reconciliation. The plan and latest outcome travel together so callers
/// cannot accidentally retry a report against a different target set.
pub(crate) struct DisplayOwnerReconciliationRecovery {
    plan: DisplayOwnerReconciliationPlan,
    outcome: DisplayOwnerReconciliationOutcome,
}

impl DisplayOwnerReconciliationRecovery {
    /// Starts teardown and captures its first outcome as one recovery unit.
    pub(crate) fn begin<State: 'static>(
        plan: DisplayOwnerReconciliationPlan,
        registry: &mut DisplayDeviceOwnerRegistry,
        topology: &mut DisplayTopologyOwner,
        control: &CompositorSourceControl<State>,
        session: &SessionOwner,
    ) -> Self {
        let outcome = DisplayOwnerReconciliationExecutor::execute_teardown(
            &plan, registry, topology, control, session,
        );
        Self { plan, outcome }
    }

    /// Resumes the same teardown operation, replacing the stored outcome only
    /// after the executor returns a complete next recovery state.
    pub(crate) fn retry<State: 'static>(
        &mut self,
        registry: &mut DisplayDeviceOwnerRegistry,
        topology: &mut DisplayTopologyOwner,
        control: &CompositorSourceControl<State>,
        session: &SessionOwner,
    ) {
        if self.outcome.teardown_report.is_none() {
            return;
        }
        let previous = std::mem::replace(
            &mut self.outcome,
            DisplayOwnerReconciliationOutcome {
                blocked_by_teardown: self.plan.owners_to_teardown.clone(),
                teardown_targets: self.plan.owners_to_teardown.clone(),
                registered_owners: Vec::new(),
                admission_failure: None,
                rollback_failures: Vec::new(),
                unregistered_owners: Vec::new(),
                teardown_report: None,
                shutdown_failures: Vec::new(),
                shutdown_completed: Vec::new(),
                teardown_error: Some("reconciliation recovery transition in progress".to_owned()),
            },
        );
        self.outcome = DisplayOwnerReconciliationExecutor::retry_pending_teardown(
            &self.plan, registry, topology, control, session, previous,
        );
    }

    /// Starts admission only after every teardown target has actually
    /// disappeared from the worker-lifetime registry. A completed report alone
    /// is not sufficient evidence that owner shutdown succeeded.
    pub(crate) fn admit<State: 'static>(
        &mut self,
        registry: &mut DisplayDeviceOwnerRegistry,
        control: &CompositorSourceControl<State>,
        session: &SessionOwner,
    ) {
        self.outcome = DisplayOwnerReconciliationExecutor::execute_admission(
            &self.plan, registry, control, session,
        );
    }

    pub(crate) fn plan(&self) -> &DisplayOwnerReconciliationPlan {
        &self.plan
    }

    pub(crate) fn outcome(&self) -> &DisplayOwnerReconciliationOutcome {
        &self.outcome
    }

    pub(crate) fn is_waiting(&self) -> bool {
        !self.outcome.blocked_by_teardown.is_empty()
            || self.outcome.teardown_error.is_some()
            || !self.outcome.shutdown_failures.is_empty()
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        DisplayOwnerReconciliationPlan,
        DisplayOwnerReconciliationOutcome,
    ) {
        (self.plan, self.outcome)
    }
}
