// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Durable, physical-monitor-scoped Display preferences.

mod application_plan;
mod codec;
mod errors;
mod identity;
mod layout;
mod layout_codec;
mod manager;
mod record;
mod resolution;

pub use application_plan::{
    DisplayPreferenceApplicationCoordinator, DisplayPreferenceApplicationError,
    DisplayPreferenceApplicationPlan, DisplayPreferenceCommitError,
    DisplayPreferenceApplicationPlanner,
};
pub use errors::DisplayPreferencesError;
pub use identity::{DisplayPhysicalUnitKey, DisplayPreferenceIdentity};
pub use manager::DisplayPreferencesManager;
pub use layout::{DisplayPersistentCloneGroup, DisplayPersistentLayout};
pub use resolution::{
    DisplayPersistentCloneGroupResolution, DisplayPersistentCloneGroupState,
    DisplayPersistentLayoutResolution, DisplayPersistentLayoutResolutionError,
    DisplayPersistentLayoutResolver,
    DisplayPersistentUnitResolution, DisplayPersistentUnitState,
    DisplayPreferenceResolution, DisplayPreferenceResolutionState, DisplayPreferenceResolver,
    DisplayConnectorPreferenceResolution, DisplayConnectorPreferenceResolutionState,
};
pub use record::{
    DisplayMonitorPreference, DisplayPreferencesSnapshot, PersistedDisplayMode,
    PersistedRefreshPolicy,
};
