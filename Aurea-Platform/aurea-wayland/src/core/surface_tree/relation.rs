// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! One parent-child relation and its double-buffered subsurface state.

use crate::WaylandSurfaceId;

use super::{PendingStacking, SubsurfaceMode, SubsurfacePosition};

#[derive(Clone, Debug)]
pub(super) struct SubsurfaceRelation {
    pub(super) parent: WaylandSurfaceId,
    pub(super) child: WaylandSurfaceId,
    pub(super) current_position: SubsurfacePosition,
    pub(super) pending_position: Option<SubsurfacePosition>,
    pub(super) mode: SubsurfaceMode,
    pub(super) pending_stacking: Option<PendingStacking>,
    pub(super) has_cached_surface_commit: bool,
}

impl SubsurfaceRelation {
    pub(super) fn new(parent: WaylandSurfaceId, child: WaylandSurfaceId) -> Self {
        Self {
            parent,
            child,
            current_position: SubsurfacePosition::default(),
            pending_position: None,
            mode: SubsurfaceMode::Synchronized,
            pending_stacking: None,
            has_cached_surface_commit: false,
        }
    }

    pub(super) fn effectively_synchronized(&self, parent_effectively_synchronized: bool) -> bool {
        parent_effectively_synchronized || self.mode == SubsurfaceMode::Synchronized
    }
}
