// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Atomic ownership bundle for one group-aware Display/KMS transition.

use crate::{
    DisplayPreparedKmsScanoutGroupSet, DisplayScanoutGroupTransition, DisplayTargetScanoutGroup,
    DisplayTransitionIdentity,
};

/// Keeps the immutable group transition and its complete prepared resource set
/// under one owner until the slot/publication path accepts the transition.
///
/// The set constructor has already validated exact physical-owner and logical
/// membership coverage against this transition. This wrapper prevents callers
/// from pairing a prepared set with a different transition identity.
pub struct DisplayPreparedKmsScanoutTransition {
    transition: DisplayScanoutGroupTransition,
    resources: DisplayPreparedKmsScanoutGroupSet,
}

impl DisplayPreparedKmsScanoutTransition {
    pub fn new(
        transition: DisplayScanoutGroupTransition,
        resources: DisplayPreparedKmsScanoutGroupSet,
    ) -> Result<
        Self,
        (
            DisplayPreparedKmsScanoutTransitionError,
            DisplayPreparedKmsScanoutGroupSet,
        ),
    > {
        if transition.identity() != resources.identity() {
            return Err((
                DisplayPreparedKmsScanoutTransitionError::TransitionIdentityMismatch,
                resources,
            ));
        }

        Ok(Self {
            transition,
            resources,
        })
    }

    pub const fn identity(&self) -> DisplayTransitionIdentity {
        self.transition.identity()
    }

    pub const fn transition(&self) -> &DisplayScanoutGroupTransition {
        &self.transition
    }

    pub const fn resources(&self) -> &DisplayPreparedKmsScanoutGroupSet {
        &self.resources
    }

    /// Grants the serialized publication path exclusive access to the prepared
    /// physical groups while keeping transition identity and membership scope
    /// inside this bundle.
    pub(crate) fn resources_mut(&mut self) -> &mut DisplayPreparedKmsScanoutGroupSet {
        &mut self.resources
    }

    /// Confirms that the transition's complete target topology is exactly the
    /// topology admitted by the immutable route plan in the device slot.
    pub fn matches_plan(
        &self,
        identity: DisplayTransitionIdentity,
        plan: &crate::DisplayRouteTransitionPlan,
    ) -> bool {
        if self.identity() != identity || plan.device_scope() != Some(identity.device()) {
            return false;
        }
        let Ok(expected) = plan.target_scanout_groups() else {
            return false;
        };
        let mut actual = self
            .transition
            .deltas()
            .iter()
            .filter_map(|delta| match delta {
                crate::DisplayScanoutGroupDelta::Addition { target }
                | crate::DisplayScanoutGroupDelta::Retained { target, .. }
                | crate::DisplayScanoutGroupDelta::MembershipUpdate { target, .. }
                | crate::DisplayScanoutGroupDelta::Reconfiguration { target, .. } => {
                    Some(target.clone())
                }
                crate::DisplayScanoutGroupDelta::RetirementCandidate { .. } => None,
            })
            .collect::<Vec<DisplayTargetScanoutGroup>>();
        actual.sort_by_key(|group| (group.device, group.crtc));
        actual == expected
    }

    pub fn into_parts(
        self,
    ) -> (
        DisplayScanoutGroupTransition,
        DisplayPreparedKmsScanoutGroupSet,
    ) {
        (self.transition, self.resources)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPreparedKmsScanoutTransitionError {
    TransitionIdentityMismatch,
}

impl std::fmt::Display for DisplayPreparedKmsScanoutTransitionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TransitionIdentityMismatch => {
                formatter.write_str("prepared scanout resources belong to another group transition")
            }
        }
    }
}

impl std::error::Error for DisplayPreparedKmsScanoutTransitionError {}
