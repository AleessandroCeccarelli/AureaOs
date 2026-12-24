// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! A pointer position in global logical coordinates, owned by AureaOS.
//!
//! Shell-surface pointer handlers (toasts, notification center, clipboard
//! flyout, Quick Settings, Settings) take this instead of a Wayland-library
//! point, so they keep working unchanged when the protocol layer is replaced.
//! Conversion from the current seat type happens once, at the dispatch edge.

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PointerLocation {
    pub x: f64,
    pub y: f64,
}

impl PointerLocation {
    pub(crate) const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}
