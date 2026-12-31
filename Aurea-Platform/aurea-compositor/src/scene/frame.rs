// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable scene publication consumed by future renderer implementations.

use std::sync::Arc;

use super::SceneNode;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneSnapshot {
    generation: u64,
    nodes: Arc<[SceneNode]>,
}

impl SceneSnapshot {
    pub(super) fn new(generation: u64, nodes: Vec<SceneNode>) -> Self {
        Self {
            generation,
            nodes: Arc::from(nodes),
        }
    }

    pub const fn generation(&self) -> u64 {
        self.generation
    }

    pub fn nodes(&self) -> &[SceneNode] {
        &self.nodes
    }
}
