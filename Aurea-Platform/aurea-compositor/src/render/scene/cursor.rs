// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Cursor and pointer presentation captured by the render-scene manager.

use super::*;

impl<'a> RenderScene<'a> {
    /// Adds the client-provided cursor surface at the pointer's global location.
    ///
    /// Wayland defines the cursor surface origin as pointer location minus its
    /// surface-local hotspot. Keeping it in the scene makes it use the same
    /// validated SHM upload/cache and output clipping path as other surfaces.
    pub fn with_cursor(
        mut self,
        status: &CursorImageStatus,
        pointer_location: Option<Point<f64, Logical>>,
        native_cursor_scale: f64,
    ) -> Self {
        self.native_cursor_scale = if native_cursor_scale.is_finite() {
            native_cursor_scale.clamp(1.0, 3.0)
        } else {
            1.0
        };
        let Some(pointer_location) = pointer_location else {
            return self;
        };

        // Caption hover is derived from the same API hit geometry as clicks.
        // This keeps visual feedback and activation aligned at every scale.
        for window in &mut self.window_chrome {
            let local_x = pointer_location.x - f64::from(window.location.x);
            let local_y = pointer_location.y - f64::from(window.location.y);
            window.hovered_control = aurea_desktop_api::window_chrome::caption_action_at(
                local_x,
                local_y,
                f64::from(window.size.w),
                f64::from(window.size.h),
            );
        }

        let cursor_anchor = pointer_location.to_i32_round::<i32>();

        match status {
            CursorImageStatus::Hidden => {}
            CursorImageStatus::Named(icon) => {
                self.native_cursor_location =
                    Some(render_cursor::default_cursor_origin(pointer_location));
                self.native_cursor_pointer_location = Some(pointer_location);
                self.native_cursor_asset =
                    Some(crate::input::cursor_theme::asset_name_for_icon(icon.name()));
            }
            CursorImageStatus::Surface(surface) => {
                if !surface.alive() {
                    return self;
                }

                let hotspot = with_states(surface, |states| {
                    states.data_map.get::<CursorImageSurfaceData>().map(|data| {
                        data.lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .hotspot
                    })
                });

                let Some(hotspot) = hotspot else {
                    return self;
                };

                let location: Point<i32, Logical> =
                    (pointer_location - hotspot.to_f64()).to_i32_round();
                self.cursor_surface = Some((surface.clone(), location, cursor_anchor));
            }
        }

        self
    }

    /// Returns the compositor-owned cursor origin in global logical coordinates.
    ///
    /// Client-provided cursor surfaces are kept in the regular Wayland surface tree.
    pub fn native_cursor_location(&self) -> Option<Point<i32, Logical>> {
        self.native_cursor_location
    }

    /// Returns the global logical pointer position used to anchor a named cursor.
    pub fn native_cursor_pointer_location(&self) -> Option<Point<f64, Logical>> {
        self.native_cursor_pointer_location
    }

    /// Returns the canonical AureaOS asset selected for a named cursor.
    pub fn native_cursor_asset(&self) -> Option<&'static str> {
        self.native_cursor_asset
    }

    /// Returns the current scale for the compositor-owned cursor image.
    pub fn native_cursor_scale(&self) -> f64 {
        self.native_cursor_scale
    }

    /// Adds the short-lived historical positions used by the native cursor trail.
    pub fn with_cursor_trail(mut self, samples: Vec<CursorTrailSample>) -> Self {
        self.cursor_trail = samples;
        self
    }

    /// Returns newest-first cursor trail samples for this render frame.
    pub fn cursor_trail(&self) -> &[CursorTrailSample] {
        &self.cursor_trail
    }
}
