// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_drm::DrmDeviceIdentity;

use super::super::owner::DisplayDeviceOwner;

/// Result of a sequential admission attempt.
///
/// Owners that could not be shut down during rollback remain owned by this
/// value. The composition root must retain and retry their teardown; dropping
/// this value is not a valid recovery strategy while retained owners exist.
pub(crate) struct DisplayMultiDeviceAdmissionOutcome {
    pub(crate) owners: Vec<DisplayDeviceOwner>,
    pub(crate) admission_failure: Option<(DrmDeviceIdentity, String)>,
    pub(crate) rollback_failures: Vec<(DrmDeviceIdentity, String)>,
}

impl DisplayMultiDeviceAdmissionOutcome {
    pub(crate) fn is_complete(&self) -> bool {
        self.admission_failure.is_none() && self.rollback_failures.is_empty()
    }

    pub(crate) fn retained_owner_identities(&self) -> Vec<DrmDeviceIdentity> {
        self.owners.iter().map(|owner| owner.identity()).collect()
    }

    /// Retries teardown only for owners retained by the previous rollback.
    /// Successful owners are dropped from the retained set; failures remain
    /// owned by this outcome with their latest diagnostic.
    pub(crate) fn retry_rollback<State: 'static>(
        &mut self,
        control: &aurea_compositor::service::CompositorSourceControl<State>,
        session: &super::super::super::session::SessionOwner,
    ) {
        let mut retained = Vec::new();
        let mut failures = Vec::new();

        while let Some(mut owner) = self.owners.pop() {
            let identity = owner.identity();
            if let Err(error) = owner.shutdown(control, session) {
                failures.push((identity, error.to_string()));
                retained.push(owner);
            }
        }

        retained.reverse();
        self.owners = retained;
        self.rollback_failures = failures;
    }

    /// Reports whether no rollback obligation remains. A fully successful
    /// admission has no rollback to perform and therefore also returns true.
    pub(crate) fn rollback_complete(&self) -> bool {
        self.admission_failure.is_none()
            || (self.owners.is_empty() && self.rollback_failures.is_empty())
    }
}
