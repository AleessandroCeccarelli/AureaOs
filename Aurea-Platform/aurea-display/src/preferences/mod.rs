// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Durable, physical-monitor-scoped Display preferences.

mod codec;
mod errors;
mod identity;
mod manager;
mod record;
mod resolution;

pub use errors::DisplayPreferencesError;
pub use identity::{DisplayPhysicalUnitKey, DisplayPreferenceIdentity};
pub use manager::DisplayPreferencesManager;
pub use resolution::{DisplayPreferenceResolution, DisplayPreferenceResolutionState, DisplayPreferenceResolver};
pub use record::{
    DisplayMonitorPreference, DisplayPreferencesSnapshot, PersistedDisplayMode,
    PersistedRefreshPolicy,
};
