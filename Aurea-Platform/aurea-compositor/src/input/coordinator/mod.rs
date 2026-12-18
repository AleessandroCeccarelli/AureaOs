// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Device-independent interaction coordination.

mod coordinator;
mod ownership;
mod sequence;
mod source;

pub use coordinator::{CoordinatorError, InteractionCoordinator};
pub use ownership::InteractionOwner;
pub use sequence::{InteractionKey, InteractionPhase};
pub use source::InputSource;
