// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

mod manager;
mod outcome;

pub use manager::{DrmCardInventoryReconciliationError, DrmCardInventoryReconciliationManager};
pub use outcome::DrmCardInventoryDelta;
