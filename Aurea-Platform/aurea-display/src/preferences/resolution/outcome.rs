// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Explicit outcomes for persisted preference resolution.

use aurea_desktop_api::display::DisplayId;
use super::super::{DisplayMonitorPreference, DisplayPhysicalUnitKey};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPreferenceResolutionState {
    Matched(DisplayId),
    Missing,
    Ambiguous,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayPreferenceResolution {
    pub identity: DisplayPhysicalUnitKey,
    pub preference: DisplayMonitorPreference,
    pub state: DisplayPreferenceResolutionState,
}
