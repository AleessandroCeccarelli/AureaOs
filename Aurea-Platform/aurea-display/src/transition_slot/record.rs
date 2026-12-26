// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable transition identity and route plan with mutable lifecycle state.

use crate::{DisplayPreparedResources, DisplayRouteTransitionPlan};

use super::{DisplayTransitionIdentity, DisplayTransitionState};

/// One device transition. Its identity and plan never change after admission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayTransitionRecord<R = ()> {
    identity: DisplayTransitionIdentity,
    plan: DisplayRouteTransitionPlan,
    state: DisplayTransitionState,
    prepared_resources: Option<DisplayPreparedResources<R>>,
}

impl<R> DisplayTransitionRecord<R> {
    pub(crate) const fn new(
        identity: DisplayTransitionIdentity,
        plan: DisplayRouteTransitionPlan,
    ) -> Self {
        Self {
            identity,
            plan,
            state: DisplayTransitionState::Planned,
            prepared_resources: None,
        }
    }

    pub const fn identity(&self) -> DisplayTransitionIdentity {
        self.identity
    }
    pub const fn plan(&self) -> &DisplayRouteTransitionPlan {
        &self.plan
    }
    pub const fn state(&self) -> DisplayTransitionState {
        self.state
    }
    pub fn prepared_resources(&self) -> Option<&DisplayPreparedResources<R>> {
        self.prepared_resources.as_ref()
    }
    pub fn prepared_resources_mut(&mut self) -> Option<&mut DisplayPreparedResources<R>> {
        self.prepared_resources.as_mut()
    }
    pub(crate) fn install_prepared_resources(&mut self, resources: DisplayPreparedResources<R>) {
        self.prepared_resources = Some(resources);
        self.state = DisplayTransitionState::Prepared;
    }

    pub(crate) fn set_state(&mut self, state: DisplayTransitionState) {
        self.state = state;
    }
}
