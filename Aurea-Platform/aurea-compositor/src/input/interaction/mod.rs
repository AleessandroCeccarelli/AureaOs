// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-independent interaction policy shared by pointing-device providers.

mod engine;
mod gesture;
mod profile;
mod profile_store;

pub use engine::InteractionEngine;
pub use gesture::{GesturePhase, PointingGesture, PointingInteraction};
pub use profile::{GestureBinding, GestureProfile, GestureProfileError};
pub(crate) use profile_store::GestureProfileStore;
