// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Preference data independent from transient runtime output identifiers.

use super::{DisplayPersistentLayout, DisplayPhysicalUnitKey};

/// Persistable fixed-mode request. Native mode indices are never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayMonitorPreference {
    pub enabled: bool,
    pub position_x: i32,
    pub position_y: i32,
    /// Fractional scale numerator; denominator is the API's fixed value 120.
    pub scale_numerator: u32,
    /// None delegates mode selection to the Display policy engine.
    pub mode: Option<PersistedDisplayMode>,
    pub refresh_policy: PersistedRefreshPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PersistedDisplayMode {
    pub width: u32,
    pub height: u32,
    pub refresh_millihz: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersistedRefreshPolicy {
    Automatic,
    Fixed,
    PreferVariable,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DisplayPreferencesSnapshot {
    pub monitors: Vec<(DisplayPhysicalUnitKey, DisplayMonitorPreference)>,
    pub primary: Option<DisplayPhysicalUnitKey>,
    pub layout: DisplayPersistentLayout,
}
