// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! One exact scene surface and its renderer-use lease.

use aurea_wayland::{BufferUseLease, SurfaceCommitSnapshot};

use crate::scene::SceneNode;

/// Immutable render input whose backing buffer is leased until completion.
///
/// Complete the frame through `RendererInputManager` after all renderer reads
/// finish. The lease is intentionally single-owner and cannot be cloned.
#[derive(Debug)]
pub struct RendererSurfaceFrame {
    node: SceneNode,
    content: SurfaceCommitSnapshot,
    lease: BufferUseLease,
}

impl RendererSurfaceFrame {
    pub(crate) fn new(
        node: SceneNode,
        content: SurfaceCommitSnapshot,
        lease: BufferUseLease,
    ) -> Self {
        Self {
            node,
            content,
            lease,
        }
    }

    pub fn node(&self) -> &SceneNode {
        &self.node
    }

    pub fn content(&self) -> &SurfaceCommitSnapshot {
        &self.content
    }

    pub(crate) fn into_lease(self) -> BufferUseLease {
        self.lease
    }
}
