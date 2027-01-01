// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_compositor::service::CompositorSourceControl;
use aurea_drm::DrmDeviceIdentity;

use super::super::super::session::SessionOwner;
use super::super::{DisplayDeviceOwner, admit_drm_candidate};
use super::outcome::DisplayMultiDeviceAdmissionOutcome;
use super::plan::DisplayDeviceAdmissionPlan;

/// Executes a prevalidated admission plan sequentially and rolls back in
/// reverse order after the first failure. Failed teardown owners are retained
/// in the returned outcome for an explicit later retry.
pub(crate) struct DisplayMultiDeviceAdmissionExecutor;

impl DisplayMultiDeviceAdmissionExecutor {
    pub(crate) fn execute<State: 'static>(
        plan: &DisplayDeviceAdmissionPlan,
        control: &CompositorSourceControl<State>,
        session: &SessionOwner,
    ) -> DisplayMultiDeviceAdmissionOutcome {
        let mut owners = Vec::with_capacity(plan.candidates().len());
        let mut admission_failure = None;

        for candidate in plan.candidates() {
            let identity = candidate.identity();
            let admitted = match admit_drm_candidate(session, candidate.clone()) {
                Ok(admitted) => admitted,
                Err(error) => {
                    admission_failure = Some((identity, error.to_string()));
                    break;
                }
            };

            match DisplayDeviceOwner::register(admitted, control, session) {
                Ok(owner) => owners.push(owner),
                Err(error) => {
                    admission_failure = Some((identity, error.to_string()));
                    break;
                }
            }
        }

        let mut rollback_failures = Vec::new();
        if admission_failure.is_some() {
            let mut retained = Vec::new();
            while let Some(mut owner) = owners.pop() {
                let identity: DrmDeviceIdentity = owner.identity();
                match owner.shutdown(control, session) {
                    Ok(()) => {}
                    Err(error) => {
                        rollback_failures.push((identity, error.to_string()));
                        retained.push(owner);
                    }
                }
            }
            retained.reverse();
            owners = retained;
        }

        DisplayMultiDeviceAdmissionOutcome {
            owners,
            admission_failure,
            rollback_failures,
        }
    }
}
