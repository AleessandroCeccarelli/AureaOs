// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable transition identity and route plan with mutable lifecycle state.

use crate::{
    DisplayPreparedKmsScanoutTransition, DisplayPreparedResources, DisplayRouteTransitionPlan,
};

use super::{DisplayTransitionIdentity, DisplayTransitionState};

/// One device transition. Its identity and plan never change after admission.
pub struct DisplayTransitionRecord<R = ()> {
    identity: DisplayTransitionIdentity,
    plan: DisplayRouteTransitionPlan,
    state: DisplayTransitionState,
    prepared_resources: Option<DisplayPreparedResources<R>>,
    prepared_scanout_transition: Option<DisplayPreparedKmsScanoutTransition>,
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
            prepared_scanout_transition: None,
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
    pub fn prepared_scanout_transition(&self) -> Option<&DisplayPreparedKmsScanoutTransition> {
        self.prepared_scanout_transition.as_ref()
    }

    pub(crate) fn prepared_scanout_transition_mut(
        &mut self,
    ) -> Option<&mut DisplayPreparedKmsScanoutTransition> {
        self.prepared_scanout_transition.as_mut()
    }
    pub(crate) fn install_prepared_resources(&mut self, resources: DisplayPreparedResources<R>) {
        self.prepared_resources = Some(resources);
        self.state = DisplayTransitionState::Prepared;
    }

    pub(crate) fn install_prepared_scanout_transition(
        &mut self,
        transition: DisplayPreparedKmsScanoutTransition,
    ) {
        self.prepared_scanout_transition = Some(transition);
        self.state = DisplayTransitionState::Prepared;
    }

    pub(crate) fn set_state(&mut self, state: DisplayTransitionState) {
        self.state = state;
    }
}

impl<R> std::fmt::Debug for DisplayTransitionRecord<R> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DisplayTransitionRecord")
            .field("identity", &self.identity)
            .field("plan", &self.plan)
            .field("state", &self.state)
            .field("has_prepared_resources", &self.prepared_resources.is_some())
            .field(
                "has_prepared_scanout_transition",
                &self.prepared_scanout_transition.is_some(),
            )
            .finish()
    }
}
