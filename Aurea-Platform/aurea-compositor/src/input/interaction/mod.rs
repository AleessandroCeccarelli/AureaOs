// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-independent interaction policy shared by pointing-device providers.

mod engine;
mod gesture;
mod profile;
mod profile_store;

pub use aurea_desktop_api::input::{GestureProfile, GestureProfileError};
pub use engine::InteractionEngine;
pub use gesture::{GesturePhase, PointingGesture, PointingInteraction};
pub use profile::GestureBinding;
pub(crate) use profile::resolve_gesture_profile;
pub(crate) use profile_store::GestureProfileStore;
