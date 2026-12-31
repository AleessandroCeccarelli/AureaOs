// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded scene assembly and deterministic stacking order.

use std::collections::HashSet;

use aurea_wayland::WaylandSurfaceId;

use super::{SceneError, SceneNode};

/// Maximum placements in one immutable scene snapshot.
pub const MAX_SCENE_NODES: usize = 16_384;

#[derive(Debug, Default)]
pub struct SceneBuilder {
    nodes: Vec<SceneNode>,
    surfaces: HashSet<WaylandSurfaceId>,
}

impl SceneBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, node: SceneNode) -> Result<(), SceneError> {
        if self.nodes.len() >= MAX_SCENE_NODES {
            return Err(SceneError::TooManyNodes);
        }
        if !self.surfaces.insert(node.surface().clone()) {
            return Err(SceneError::DuplicateSurface);
        }
        self.nodes.push(node);
        Ok(())
    }

    pub(super) fn finish(mut self, generation: u64) -> super::SceneSnapshot {
        self.nodes
            .sort_by_key(|node| (node.layer(), node.stacking_order()));
        super::SceneSnapshot::new(generation, self.nodes)
    }
}
