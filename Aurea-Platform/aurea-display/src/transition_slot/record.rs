// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable transition identity and route plan with mutable lifecycle state.

use crate::DisplayRouteTransitionPlan;

use super::{DisplayTransitionIdentity, DisplayTransitionState};

/// One device transition. Its identity and plan never change after admission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayTransitionRecord {
    identity: DisplayTransitionIdentity,
    plan: DisplayRouteTransitionPlan,
    state: DisplayTransitionState,
}

impl DisplayTransitionRecord {
    pub(crate) const fn new(
        identity: DisplayTransitionIdentity,
        plan: DisplayRouteTransitionPlan,
    ) -> Self {
        Self { identity, plan, state: DisplayTransitionState::Prepared }
    }

    pub const fn identity(&self) -> DisplayTransitionIdentity { self.identity }
    pub const fn plan(&self) -> &DisplayRouteTransitionPlan { &self.plan }
    pub const fn state(&self) -> DisplayTransitionState { self.state }

    pub(crate) fn set_state(&mut self, state: DisplayTransitionState) {
        self.state = state;
    }
}
