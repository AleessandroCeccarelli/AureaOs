// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Modular, technology-independent window style contracts.

mod behavior;
mod controller;
mod focus;
pub mod metrics;
mod motion;
mod shadow;
mod snapshot;
mod surface;

pub use behavior::WindowBehaviorPolicy;
pub use controller::{WindowStyleController, WindowStyleError, WindowStyleProvider};
pub use focus::WindowFocusStyle;
pub use metrics::*;
pub use motion::{
    WindowMotionPolicy, WindowMotionRect, WindowTransition, WindowTransitionFrame,
    WindowTransitionKind,
};
pub use shadow::{WindowElevation, WindowShadowStyle};
pub use snapshot::WindowStyleSnapshot;
pub use surface::WindowSurfaceStyle;

#[cfg(test)]
#[path = "../../tests/unit/window_style/mod_tests.rs"]
mod tests;
