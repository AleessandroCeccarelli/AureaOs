// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Parent-relative subsurface position values.

/// Position of a subsurface origin in its parent's coordinate space.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::core) struct SubsurfacePosition {
    pub(in crate::core) x: i32,
    pub(in crate::core) y: i32,
}
