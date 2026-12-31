// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Atomic ownership bundle for one group-aware Display/KMS transition.

use crate::{
    DisplayPreparedKmsScanoutGroupSet, DisplayScanoutGroupTransition,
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
    ) -> Result<Self, (DisplayPreparedKmsScanoutTransitionError, DisplayPreparedKmsScanoutGroupSet)> {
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

    pub fn into_parts(
        self,
    ) -> (DisplayScanoutGroupTransition, DisplayPreparedKmsScanoutGroupSet) {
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
            Self::TransitionIdentityMismatch => formatter.write_str(
                "prepared scanout resources belong to another group transition",
            ),
        }
    }
}

impl std::error::Error for DisplayPreparedKmsScanoutTransitionError {}
