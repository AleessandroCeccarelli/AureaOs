// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Effective visible window bounds after protocol clamping.

/// Window geometry visible bounds after intersection with surface-tree bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::xdg_shell) struct EffectiveWindowGeometry {
    pub(in crate::xdg_shell) x: i32,
    pub(in crate::xdg_shell) y: i32,
    pub(in crate::xdg_shell) width: u32,
    pub(in crate::xdg_shell) height: u32,
}
