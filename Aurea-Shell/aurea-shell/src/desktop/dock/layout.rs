// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Output-relative logical geometry for the full-width Aurea Dock.

use super::DockAppearance;

/// Logical rectangle used by the Dock layout and hit-testing layers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl DockRect {
    pub fn contains(self, point: (f32, f32)) -> bool {
        point.0 >= self.x
            && point.1 >= self.y
            && point.0 < self.x + self.width
            && point.1 < self.y + self.height
    }
}

/// Geometry shared by Dock rendering, pointer hit testing and reveal policy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockLayout {
    surface: DockRect,
    launcher_mark: DockRect,
    system_status: DockRect,
}

impl DockLayout {
    /// Calculates the Dock in logical output coordinates.
    ///
    /// The Dock is a single continuous bar spanning the complete output width.
    /// Its bottom inset lifts it from the display edge, so it floats on-screen
    /// instead of being attached to the physical bottom border. The Aurea mark
    /// is anchored on the left and protrudes equally above and below the bar.
    /// Invalid or undersized output geometry is rejected rather than clipped.
    pub fn for_output(output_size: (f32, f32), appearance: DockAppearance) -> Option<Self> {
        let (width, height) = output_size;
        if !width.is_finite()
            || !height.is_finite()
            || width <= 0.0
            || height <= 0.0
            || !appearance.surface_height.is_finite()
            || !appearance.launcher_mark_height.is_finite()
            || !appearance.launcher_mark_overhang.is_finite()
            || appearance.launcher_mark_overhang < 0.0
            || !appearance.bottom_inset.is_finite()
            || appearance.surface_height <= 0.0
            || appearance.launcher_mark_height <= 0.0
            || appearance.bottom_inset < 0.0
            || appearance.bottom_inset + appearance.surface_height > height
        {
            return None;
        }

        let surface_y = height - appearance.bottom_inset - appearance.surface_height;
        let mark_size = appearance.launcher_mark_height;
        let mark_y = surface_y - appearance.launcher_mark_overhang;
        // The launcher mark is anchored to the left side; it is not centered
        // and must remain independent from the running-applications viewport.
        let mark_x = 18.0_f32;
        if mark_x < 0.0 || mark_size + mark_x > width || mark_y < 0.0 || mark_y + mark_size > height
        {
            return None;
        }

        let status_available_width = (width - mark_x - mark_size - 40.0).max(0.0);
        let status_width = 176.0_f32.min(status_available_width);
        let status_inset = 20.0_f32.min((width - status_width).max(0.0));

        Some(Self {
            surface: DockRect {
                x: 0.0,
                y: surface_y,
                width,
                height: appearance.surface_height,
            },
            launcher_mark: DockRect {
                x: mark_x,
                y: mark_y,
                width: mark_size,
                height: mark_size,
            },
            // Reserve a stable right-hand interaction zone for clock and system
            // indicators. It shares the Dock surface's vertical bounds.
            system_status: DockRect {
                x: width - status_width - status_inset,
                y: surface_y,
                width: status_width,
                height: appearance.surface_height,
            },
        })
    }

    pub const fn surface(self) -> DockRect {
        self.surface
    }

    pub const fn launcher_mark(self) -> DockRect {
        self.launcher_mark
    }

    /// Right-hand area reserved for the clock and system-status controls.
    pub const fn system_status(self) -> DockRect {
        self.system_status
    }

    /// The launcher mark extends the Dock's pointer target above and below its bar.
    pub fn contains_pointer(self, point: (f32, f32)) -> bool {
        self.surface.contains(point) || self.launcher_mark.contains(point)
    }
}

#[cfg(test)]
mod tests {
    use super::DockLayout;
    use crate::desktop::{DesktopTheme, dock::DockAppearance};

    #[test]
    fn launcher_mark_is_left_anchored_and_protrudes_equally_above_and_below_the_shelf() {
        let appearance = DockAppearance::for_theme(DesktopTheme::Light);
        let layout = DockLayout::for_output((1920.0, 1080.0), appearance).unwrap();
        let surface = layout.surface();
        let mark = layout.launcher_mark();

        assert_eq!(surface.x, 0.0);
        assert_eq!(surface.width, 1920.0);
        assert_eq!(surface.y + surface.height, 1068.0);
        assert_eq!(surface.height, 68.0);
        assert!(mark.y < surface.y);
        assert!(mark.y + mark.height > surface.y + surface.height);
        assert_eq!(surface.y - mark.y, 10.0);
        assert_eq!(mark.y + mark.height - (surface.y + surface.height), 10.0);
        assert!(mark.y >= 0.0);
        assert!(mark.y + mark.height <= 1080.0);
        assert_eq!(mark.x, 18.0);
        assert!(mark.x + mark.width < layout.system_status().x);
        let status = layout.system_status();
        assert_eq!(status.y, surface.y);
        assert_eq!(status.height, surface.height);
        assert!(status.x >= 20.0);
        assert!(status.x + status.width <= surface.width - 20.0);
        assert!(status.x + status.width < mark.x || status.x > mark.x + mark.width);
    }

    #[test]
    fn launcher_mark_is_part_of_dock_pointer_hit_testing() {
        let appearance = DockAppearance::default();
        let layout = DockLayout::for_output((1280.0, 720.0), appearance).unwrap();
        let mark = layout.launcher_mark();
        assert!(layout.contains_pointer((mark.x + 2.0, mark.y + 2.0)));
        assert!(layout.surface().contains((mark.x + 2.0, mark.y + 2.0)));
    }

    #[test]
    fn invalid_or_too_small_outputs_are_rejected() {
        let appearance = DockAppearance::default();
        assert!(DockLayout::for_output((0.0, 720.0), appearance).is_none());
        assert!(DockLayout::for_output((1280.0, 40.0), appearance).is_none());
        assert!(DockLayout::for_output((f32::NAN, 720.0), appearance).is_none());
    }
}
