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


/// Preference resolution for a connector before a public DisplayId exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayConnectorPreferenceResolutionState {
    /// Exactly one live connector and one saved record share this physical key.
    Matched,
    /// The physical key is known, but no saved record exists.
    Missing,
    /// The key occurs more than once in the live inventory or saved snapshot.
    Ambiguous,
    /// The connector has no serial-qualified persistent physical identity.
    IdentityUnavailable,
}

/// Resolution result tied to the input connector index, not a transient ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayConnectorPreferenceResolution {
    pub connector_index: usize,
    pub identity: Option<DisplayPhysicalUnitKey>,
    pub preference: Option<DisplayMonitorPreference>,
    pub state: DisplayConnectorPreferenceResolutionState,
}
