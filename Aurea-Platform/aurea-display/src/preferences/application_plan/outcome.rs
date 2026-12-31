// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed outcomes for preparing a persisted display configuration.

use aurea_desktop_api::display::DisplayConfiguration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPreferenceApplicationError {
    DuplicateCurrentDisplay,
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
}

/// A complete configuration candidate. It is not applied by this planner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayPreferenceApplicationPlan {
    pub configuration: DisplayConfiguration,
}
