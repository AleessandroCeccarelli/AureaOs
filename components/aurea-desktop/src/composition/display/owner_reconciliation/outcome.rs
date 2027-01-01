// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;

use super::super::owner::DisplayDeviceOwner;
use super::super::topology::DisplayTopologyDisableExecutionReport;

/// Execution report for one reconciliation admission phase.
/// Any owner that could not be transferred into the registry remains owned by
/// this report and must be retained by the composition recovery loop.
pub(crate) struct DisplayOwnerReconciliationOutcome {
    pub(crate) blocked_by_teardown: Vec<DrmDeviceIdentity>,
    /// Exact teardown target order bound to this recovery outcome.
    pub(crate) teardown_targets: Vec<DrmDeviceIdentity>,
    pub(crate) registered_owners: Vec<DrmDeviceIdentity>,
    pub(crate) admission_failure: Option<(DrmDeviceIdentity, String)>,
    pub(crate) rollback_failures: Vec<(DrmDeviceIdentity, String)>,
    pub(crate) unregistered_owners: Vec<DisplayDeviceOwner>,
    pub(crate) teardown_report: Option<DisplayTopologyDisableExecutionReport>,
    pub(crate) shutdown_failures: Vec<(DrmDeviceIdentity, String)>,
    /// Owners whose shutdown succeeded in an earlier or current retry pass.
    /// This prevents a later pass from treating their intentional removal as loss.
    pub(crate) shutdown_completed: Vec<DrmDeviceIdentity>,
    pub(crate) teardown_error: Option<String>,
}

impl DisplayOwnerReconciliationOutcome {
    pub(crate) fn admission_started(&self) -> bool {
        self.blocked_by_teardown.is_empty()
    }

    pub(crate) fn is_complete(&self) -> bool {
        self.blocked_by_teardown.is_empty()
            && self.admission_failure.is_none()
            && self.rollback_failures.is_empty()
            && self.unregistered_owners.is_empty()
            && self.shutdown_failures.is_empty()
            && self.teardown_error.is_none()
    }

    pub(crate) fn retained_owner_identities(&self) -> Vec<DrmDeviceIdentity> {
        self.unregistered_owners
            .iter()
            .map(DisplayDeviceOwner::identity)
            .collect()
    }
}
