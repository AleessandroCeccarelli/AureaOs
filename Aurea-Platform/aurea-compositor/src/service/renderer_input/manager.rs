// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Acquires and completes renderer reads on the Wayland owner thread.

use aurea_wayland::{BufferUseConsumer, BufferUseLeaseError, WaylandCoreState};

use crate::scene::SceneNode;

use super::{RendererInputError, RendererSurfaceFrame};

#[derive(Clone, Copy, Debug, Default)]
pub struct RendererInputManager;

impl RendererInputManager {
    /// Captures the exact committed generation represented by one scene node.
    pub fn capture(
        &self,
        state: &mut WaylandCoreState,
        node: &SceneNode,
    ) -> Result<RendererSurfaceFrame, RendererInputError> {
        let content = state
            .committed_surface_snapshot(node.surface())
            .filter(|snapshot| snapshot.generation() == node.commit_generation())
            .ok_or(RendererInputError::StaleCommit)?;
        if content.buffer().is_none() {
            return Err(RendererInputError::MissingBuffer);
        }
        let lease = state.acquire_buffer_use(
            node.surface(),
            content.attachment_generation(),
            BufferUseConsumer::Renderer,
        )?;
        Ok(RendererSurfaceFrame::new(node.clone(), content, lease))
    }

    /// Completes a frame after the renderer has finished every read of it.
    pub fn complete(
        &self,
        state: &mut WaylandCoreState,
        frame: RendererSurfaceFrame,
    ) -> Result<usize, BufferUseLeaseError> {
        state.complete_buffer_use(frame.into_lease())
    }
}
