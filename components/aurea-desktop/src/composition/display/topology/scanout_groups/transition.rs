// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Physical scanout-group transition derivation.

use aurea_display::{
    DisplayRouteTransitionPlan, DisplayScanoutGroupRegistry, DisplayScanoutGroupTransition,
    DisplayScanoutGroupTransitionError, DisplayTransitionIdentity,
};

/// Builds a value-only physical group transition from exact device state.
pub(crate) fn prepare_group_transition(
    identity: DisplayTransitionIdentity,
    plan: &DisplayRouteTransitionPlan,
    registry: &DisplayScanoutGroupRegistry,
) -> Result<DisplayScanoutGroupTransition, DisplayScanoutGroupTransitionError> {
    DisplayScanoutGroupTransition::prepare(identity, plan, registry)
}
