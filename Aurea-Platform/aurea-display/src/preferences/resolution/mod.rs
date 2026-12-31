// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Conservative resolution of saved monitor preferences against live outputs.

mod manager;
mod outcome;

pub use manager::DisplayPreferenceResolver;
pub use outcome::{DisplayPreferenceResolution, DisplayPreferenceResolutionState};
