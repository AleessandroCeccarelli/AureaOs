// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Captures and completes drag icon overlay frames.

use aurea_wayland::{BufferUseConsumer, BufferUseLeaseError, WaylandCoreState, WaylandSurfaceId};

use super::snapshot::DragOverlayFrame;

#[derive(Clone, Copy, Debug, Default)]
pub struct DragOverlayManager;

impl DragOverlayManager {
    /// Captures the active icon and acquires its exact renderer-use lease.
    pub fn capture(
        &self,
        state: &mut WaylandCoreState,
    ) -> Result<Option<DragOverlayFrame>, BufferUseLeaseError> {
        let Some(visual) = state.active_drag_visual() else {
            return Ok(None);
        };
        let surface = WaylandSurfaceId::from_resource(&visual.surface);
        let lease = state.acquire_buffer_use(
            &surface,
            visual.content.attachment_generation(),
            BufferUseConsumer::Renderer,
        )?;
        Ok(Some(DragOverlayFrame::new(visual, lease)))
    }

    /// Completes a renderer lease after the overlay buffer is no longer in use.
    pub fn complete(
        &self,
        state: &mut WaylandCoreState,
        frame: DragOverlayFrame,
    ) -> Result<usize, BufferUseLeaseError> {
        state.complete_buffer_use(frame.into_lease())
    }
}
