// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Serialized hand-off from a prepared preference plan to Display.

use aurea_desktop_api::display::{
    DisplayDescriptor, DisplayIdentityEvidence, DisplayInventoryExpectation,
    DisplayManager, DisplayManagerError,
};

use super::outcome::{
    DisplayPreferenceApplicationError, DisplayPreferenceApplicationPlan,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPreferenceCommitError {
    Plan(DisplayPreferenceApplicationError),
    Service(DisplayManagerError),
}

/// Performs the final freshness check and delegates atomic inventory checking
/// plus configuration application to the authoritative Display service.
pub struct DisplayPreferenceApplicationCoordinator;

impl DisplayPreferenceApplicationCoordinator {
    /// The input must be a fresh complete inventory observation taken directly
    /// before this call. The service then rechecks its descriptor inventory and
    /// applies under its own serialized topology/configuration boundary.
    pub fn apply(
        manager: &dyn DisplayManager,
        plan: &DisplayPreferenceApplicationPlan,
        current: &[(DisplayDescriptor, DisplayIdentityEvidence)],
    ) -> Result<(), DisplayPreferenceCommitError> {
        plan.validate_current_inventory(current)
            .map_err(DisplayPreferenceCommitError::Plan)?;

        let expected: Vec<DisplayInventoryExpectation> = plan.expected_inventory();
        manager.apply_configuration_if_inventory_matches(
            &expected,
            plan.configuration().clone(),
        ).map_err(DisplayPreferenceCommitError::Service)
    }
}
