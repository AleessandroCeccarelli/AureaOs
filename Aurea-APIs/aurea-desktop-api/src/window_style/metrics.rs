// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Canonical logical window geometry.
/// Canonical logical window geometry.
pub mod metrics {
    /// Standard system caption height.
    pub const CAPTION_HEIGHT: f64 = 36.0;
    /// Radius for ordinary AureaOS top-level windows.
    pub const WINDOW_RADIUS: f64 = 12.0;
    /// Radius for compact system surfaces and window controls.
    pub const CONTROL_RADIUS: f64 = 8.0;
    /// Standard visible border width.
    pub const WINDOW_BORDER_WIDTH: f64 = 1.0;
    /// Focus outline width, independent of display scale.
    pub const FOCUS_BORDER_WIDTH: f64 = 2.0;
    /// Focus outline corner radius.
    pub const FOCUS_CORNER_RADIUS: f64 = 10.0;
    /// Standard resize hit region, including invisible edge affordance.
    pub const RESIZE_HIT_WIDTH: f64 = 6.0;
}
