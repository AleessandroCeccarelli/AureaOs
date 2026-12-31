// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Capability-checked preparation of persisted display preferences.

mod coordinator;
mod manager;
mod outcome;

pub use coordinator::{DisplayPreferenceApplicationCoordinator, DisplayPreferenceCommitError};
pub use manager::DisplayPreferenceApplicationPlanner;
pub use outcome::{DisplayPreferenceApplicationError, DisplayPreferenceApplicationPlan};
