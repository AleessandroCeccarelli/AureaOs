// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed outcomes for preparing a persisted display configuration.

use aurea_desktop_api::display::{
    DisplayConfiguration, DisplayDescriptor, DisplayIdentityEvidence,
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
    pub configuration: DisplayConfiguration,
    source_inventory: Vec<(DisplayDescriptor, DisplayIdentityEvidence)>,
}

impl DisplayPreferenceApplicationPlan {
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
        Self { configuration, source_inventory }
    }

    pub(super) fn expected_descriptors(&self) -> Vec<DisplayDescriptor> {
        self.source_inventory.iter()
            .map(|(descriptor, _)| descriptor.clone())
            .collect()
    }
}
