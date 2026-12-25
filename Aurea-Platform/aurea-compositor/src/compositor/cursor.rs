// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! cursor operations for AureaCompositor.

use super::*;

impl AureaCompositor {
    pub fn cursor_image_status(&self) -> &CursorImageStatus {
        &self.cursor_image
    }

    /// Returns the current cursor locate animation scale for a frame timestamp.
    pub fn cursor_locate_scale(&self) -> f64 {
        self.pointing.cursor_locate_animation
            .scale_at(std::time::Instant::now())
    }

    /// Starts the first-use native cursor loading window after outputs are ready.
    ///
    /// This must run after DRM discovery: GPU/output initialization can take
    /// longer than the warm-up window started by the compositor constructor.
    /// Keeping frames scheduled here lets the asynchronous Xcursor worker and
    /// OpenGL ES upload finish even when the pointer is never moved after boot.
    pub(crate) fn begin_cursor_asset_warmup(&mut self) {
        self.pointing.cursor_asset_warmup_until =
            Some(std::time::Instant::now() + std::time::Duration::from_secs(3));
        self.request_all_output_frames();
    }

    /// Reports whether the locate effect still needs scheduled frames.
    pub fn cursor_animation_active(&self) -> bool {
        let now = std::time::Instant::now();
        let locate_active = self.pointing.cursor_locate_animation.is_active(now);
        let cursor_warmup = self
            .cursor_asset_warmup_until
            .is_some_and(|deadline| now < deadline);
        let named_cursor_animated = matches!(
            &self.cursor_image,
            CursorImageStatus::Named(icon)
                if matches!(
                    crate::input::cursor_theme::asset_name_for_icon(icon.name()),
                    "busy"
                )
        );
        let trail_active = self.pointing.cursor_trail.is_active(now);
        locate_active || trail_active || cursor_warmup || named_cursor_animated
    }
}
