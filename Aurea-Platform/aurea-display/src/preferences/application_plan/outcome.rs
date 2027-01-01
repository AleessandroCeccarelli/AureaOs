// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed outcomes for preparing a persisted display configuration.

use aurea_desktop_api::display::{
    DisplayConfiguration, DisplayDescriptor, DisplayIdentityEvidence, DisplayInventoryExpectation,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPreferenceApplicationError {
    DuplicateCurrentDisplay,
    DuplicateSavedIdentity,
    InvalidPersistentLayout,
    PrimaryLayoutMismatch,
    MissingLayoutPreference,
    MissingPreference,
    AmbiguousIdentity,
    MissingPrimary,
    DisabledPrimary,
    InvalidScale,
    UnsupportedMode,
    FixedRefreshNeedsMode,
    VariableRefreshUnavailable,
    CloneRestoreNotRepresentable,
    InvalidConfiguration,
    StaleInventory,
}

/// A complete configuration candidate tied to the exact inventory and
/// capability evidence from which it was prepared. It is not applied here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayPreferenceApplicationPlan {
    configuration: DisplayConfiguration,
    source_inventory: Vec<(DisplayDescriptor, DisplayIdentityEvidence)>,
}

impl DisplayPreferenceApplicationPlan {
    /// Returns the immutable configuration candidate produced by the planner.
    /// The plan does not expose mutable access, so callers cannot replace the
    /// validated candidate between preparation and the final freshness check.
    pub fn configuration(&self) -> &DisplayConfiguration {
        &self.configuration
    }

    /// Rejects application when identity, connection state, modes or verified
    /// capabilities differ from the inventory used during preparation.
    ///
    /// The caller must obtain a fresh complete inventory immediately before
    /// application and pass it here. Equality is order-independent.
    pub fn validate_current_inventory(
        &self,
        current: &[(DisplayDescriptor, DisplayIdentityEvidence)],
    ) -> Result<(), DisplayPreferenceApplicationError> {
        let mut canonical = current.to_vec();
        canonical.sort_by_key(|(descriptor, _)| descriptor.id);
        if canonical == self.source_inventory {
            Ok(())
        } else {
            Err(DisplayPreferenceApplicationError::StaleInventory)
        }
    }

    pub(super) fn new(
        configuration: DisplayConfiguration,
        source_inventory: Vec<(DisplayDescriptor, DisplayIdentityEvidence)>,
    ) -> Self {
        Self {
            configuration,
            source_inventory,
        }
    }

    pub(super) fn expected_inventory(&self) -> Vec<DisplayInventoryExpectation> {
        self.source_inventory
            .iter()
            .map(|(descriptor, identity)| DisplayInventoryExpectation {
                descriptor: descriptor.clone(),
                identity: identity.clone(),
            })
            .collect()
    }
}
