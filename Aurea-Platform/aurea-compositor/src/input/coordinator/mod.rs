// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Device-independent interaction coordination.

mod engine;
mod ownership;
mod sequence;
mod source;

pub use engine::{CoordinatorError, InteractionCoordinator};
pub use ownership::InteractionOwner;
pub use sequence::{InteractionKey, InteractionPhase};
pub use source::InputSource;
