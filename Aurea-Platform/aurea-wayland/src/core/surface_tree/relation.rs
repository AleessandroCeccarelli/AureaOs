// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! One parent-child relation and its double-buffered subsurface state.

use crate::WaylandSurfaceId;

use super::{PendingStacking, SubsurfaceMode, SubsurfacePosition};

#[derive(Clone, Debug)]
pub(in crate::core) struct SubsurfaceRelation {
    pub(in crate::core) parent: WaylandSurfaceId,
    pub(in crate::core) child: WaylandSurfaceId,
    pub(in crate::core) current_position: SubsurfacePosition,
    pub(in crate::core) pending_position: Option<SubsurfacePosition>,
    pub(in crate::core) mode: SubsurfaceMode,
    pub(in crate::core) pending_stacking: Option<PendingStacking>,
    pub(in crate::core) has_cached_surface_commit: bool,
}

impl SubsurfaceRelation {
    pub(in crate::core) fn new(parent: WaylandSurfaceId, child: WaylandSurfaceId) -> Self {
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

    pub(in crate::core) fn effectively_synchronized(
        &self,
        parent_effectively_synchronized: bool,
    ) -> bool {
        parent_effectively_synchronized || self.mode == SubsurfaceMode::Synchronized
    }
}
