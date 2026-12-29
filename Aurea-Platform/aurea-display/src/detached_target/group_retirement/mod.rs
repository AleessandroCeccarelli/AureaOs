// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Group-scoped preflight and retirement coordination.

mod plan;

pub(super) use plan::{
    DisplayDetachedTargetRetirementGroup,
    DisplayDetachedTargetRetirementKmsError,
    DisplayDetachedTargetRetirementPlan,
    DisplayDetachedTargetRetirementPlanError,
    DisplayScanoutGroupRetirementPreparationError,
};
