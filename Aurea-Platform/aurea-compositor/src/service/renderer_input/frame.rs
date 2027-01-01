// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! One exact scene surface and its renderer-use lease.

use aurea_wayland::{BufferUseLease, ShmPixels, SurfaceCommitSnapshot};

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

    /// Copies pixels from a supported `wl_shm` buffer while this frame's
    /// renderer-use lease remains held. The returned bytes own their storage.
    pub fn copy_shm_pixels(&self) -> Result<ShmPixels, super::RendererSurfaceReadError> {
        super::shm_read::copy_pixels(self)
    }

    pub(crate) fn into_lease(self) -> BufferUseLease {
        self.lease
    }
}
