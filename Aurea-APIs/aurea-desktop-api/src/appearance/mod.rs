// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Shared appearance and accessibility preferences for AureaOS applications.
//!
//! Actual color values remain owned by AureaOS Human Interfaces tokens. This
//! contract exposes stable semantic roles, not duplicated palette literals.

mod controller;
mod semantic;
mod snapshot;

pub mod lumen;
pub mod typography;
pub mod wire;

pub use controller::AppearanceController;
pub use semantic::{
    ColorScheme, FormProfile, FormRole, MotionRole, MotionStyle, PaletteId,
    SemanticColorRole, ThemePreference,
};
pub use snapshot::AppearanceSnapshot;
pub use controller::AppearanceProvider;

#[cfg(test)]
#[path = "../../tests/unit/appearance_tests.rs"]
mod tests;
