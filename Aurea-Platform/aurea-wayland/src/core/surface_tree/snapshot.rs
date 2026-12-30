// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable, renderer-neutral view of active subsurface topology.

use crate::WaylandSurfaceId;

/// One active child in bottom-to-top stacking order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceTreeChild {
    pub(super) surface: WaylandSurfaceId,
    pub(super) x: i32,
    pub(super) y: i32,
}

impl SurfaceTreeChild {
    pub fn surface(&self) -> &WaylandSurfaceId {
        &self.surface
    }

    pub fn position(&self) -> (i32, i32) {
        (self.x, self.y)
    }
}

/// Active parent and ordered children for one Wayland surface.
///
/// Pending subsurface relationships and pending position/stacking requests
/// are deliberately not included before their parent commit boundary.
///
/// This is an owned historical value, not a live view or a liveness lease.
/// A clone remains readable after any referenced surface is destroyed, but
/// its identities must be resolved again before a consumer acts on them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceTreeSnapshot {
    pub(super) parent: Option<WaylandSurfaceId>,
    pub(super) children_bottom_to_top: Vec<SurfaceTreeChild>,
}

impl SurfaceTreeSnapshot {
    pub fn parent(&self) -> Option<&WaylandSurfaceId> {
        self.parent.as_ref()
    }

    pub fn children_bottom_to_top(&self) -> &[SurfaceTreeChild] {
        &self.children_bottom_to_top
    }
}
