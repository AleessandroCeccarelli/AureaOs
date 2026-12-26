// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Effective visible window bounds after protocol clamping.

/// Window geometry visible bounds after intersection with surface-tree bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct EffectiveWindowGeometry {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) width: u32,
    pub(super) height: u32,
}
