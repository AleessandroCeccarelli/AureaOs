// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable input for a compositor drag-icon overlay pass.

use wayland_server::protocol::wl_surface::WlSurface;

use crate::SurfaceCommitSnapshot;

/// A point-in-time drag icon surface and its display-global logical position.
#[derive(Clone, Debug)]
pub struct DragIconSnapshot {
    pub surface: WlSurface,
    pub content: SurfaceCommitSnapshot,
    pub x: f64,
    pub y: f64,
}
