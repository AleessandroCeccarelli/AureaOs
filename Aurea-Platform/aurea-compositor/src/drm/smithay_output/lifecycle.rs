// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-output frame submission and presenter lifecycle.

use super::*;

impl SmithayDrmOutput {
    /// Completes Smithay's swapchain ownership transition after the matching VBlank.
    pub fn frame_submitted(&mut self) -> Result<bool, String> {
        // DRM devices can deliver VBlank events for CRTCs that have no
        // Smithay frame queued. Never advance the swapchain for those events.
        if !self.frame_pending {
            return Ok(false);
        }

        let completed = self
            .compositor
            .frame_submitted()
            .map(|completed| completed.is_some())
            .map_err(|error| format!("Smithay KMS VBlank completion failed: {error}"))?;
        if completed {
            self.frame_pending = false;
            self.frame_pending_since = None;
            self.mode_transition.frame_completed();
        }
        // A VBlank without a completed Smithay frame is not proof that KMS
        // released the submitted buffer. Keep ownership pending and do not
        // permit another render or a mode rollback.
        Ok(completed)
    }

    /// Returns whether a queued frame is waiting for its matching CRTC VBlank.
    pub fn has_pending_frame(&self) -> bool {
        self.frame_pending
    }

    /// Detects a KMS submission whose matching VBlank has not arrived in time.
    /// This is diagnostic only: it never releases scanout ownership itself.
    pub fn pending_frame_exceeded(&self, timeout: Duration) -> bool {
        self.frame_pending_since
            .is_some_and(|submitted_at| submitted_at.elapsed() >= timeout)
    }

    /// Returns whether the cursor decoder or animation needs another render pass.
    pub fn has_pending_cursor_work(&self) -> bool {
        self.native_cursor_texture
            .as_ref()
            .is_some_and(GlesNativeCursorTexture::has_pending_render_work)
    }

    /// Disables Smithay-managed KMS planes while the libseat session is active.
    ///
    /// This must succeed before the presenter and its GBM buffers are dropped;
    /// otherwise scanout may still reference resources owned by this object.
    pub fn disable(&mut self) -> Result<(), String> {
        self.compositor
            .clear()
            .map_err(|error| format!("Smithay KMS output disable failed: {error}"))?;
        self.frame_pending = false;
        self.frame_pending_since = None;
        Ok(())
    }

    /// Resets swapchain contents after a session/device state transition.
    pub fn reset_buffers(&mut self) {
        self.compositor.reset_buffers();
    }
}
