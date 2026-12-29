// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Physical presentation-target teardown and retirement ownership.

mod group_retirement;
mod state;

pub(super) use group_retirement::{
    DisplayDetachedTargetRetirementGroup,
    DisplayDetachedTargetRetirementPlan,
    DisplayDetachedTargetRetirementPlanError,
};
pub(super) use state::DisplayDetachedTargetState;
