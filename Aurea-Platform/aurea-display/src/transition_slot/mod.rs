// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-device serialization for Display/KMS route transitions.

mod error;
mod identity;
mod record;
mod slot;
mod state;

pub use error::DisplayTransitionSlotError;
pub use identity::DisplayTransitionIdentity;
pub use record::DisplayTransitionRecord;
pub use slot::DisplayTransitionSlot;
pub use state::DisplayTransitionState;
