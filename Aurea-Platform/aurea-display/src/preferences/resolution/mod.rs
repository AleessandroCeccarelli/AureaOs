// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Conservative resolution of saved monitor preferences against live outputs.

mod layout;
mod manager;
mod outcome;

pub use layout::{
    DisplayPersistentCloneGroupResolution, DisplayPersistentCloneGroupState,
    DisplayPersistentLayoutResolution, DisplayPersistentLayoutResolutionError,
    DisplayPersistentLayoutResolver,
    DisplayPersistentUnitResolution, DisplayPersistentUnitState,
};
pub use manager::DisplayPreferenceResolver;
pub use outcome::{
    DisplayConnectorPreferenceResolution, DisplayConnectorPreferenceResolutionState,
};
pub use outcome::{DisplayPreferenceResolution, DisplayPreferenceResolutionState};
