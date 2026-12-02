// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Geometry and material defaults for the floating dock.

/// Visual and geometric specification in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockAppearance {
    /// Surface opacity in the inclusive range 0.0..=1.0.
    pub surface_opacity: f32,
    /// Neutral, Windows 11-inspired menu-bar tint.
    pub surface_rgb: [u8; 3],
    /// Rounded corner radius; the dock uses no bevelled or chamfered edges.
    pub corner_radius: f32,
    /// Surface height, excluding the protruding Aurea mark.
    pub surface_height: f32,
    /// Height of the oversized Aurea mark.
    pub launcher_mark_height: f32,
    /// Mark protrusion above and below the surface.
    pub launcher_mark_overhang: f32,
    /// Gap between the floating surface and output bottom edge.
    pub bottom_inset: f32,
    /// Width of the quick-launch icon well.
    pub quick_launch_well_width: f32,
    /// Pinned and running application icon size.
    pub application_icon_size: f32,
    /// System status icon size.
    pub status_icon_size: f32,
}

impl Default for DockAppearance {
    fn default() -> Self {
        Self {
            surface_opacity: 0.78,
            surface_rgb: [32, 32, 32],
            corner_radius: 18.0,
            surface_height: 68.0,
            launcher_mark_height: 88.0,
            launcher_mark_overhang: 10.0,
            bottom_inset: 12.0,
            quick_launch_well_width: 208.0,
            application_icon_size: 30.0,
            status_icon_size: 20.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DockAppearance;

    #[test]
    fn launcher_mark_is_larger_than_the_dock_surface_and_app_icons() {
        let appearance = DockAppearance::default();
        assert!(appearance.launcher_mark_height > appearance.surface_height);
        assert!(appearance.launcher_mark_height > appearance.application_icon_size);
    }

    #[test]
    fn material_values_are_in_renderable_ranges() {
        let appearance = DockAppearance::default();
        assert!((0.0..=1.0).contains(&appearance.surface_opacity));
        assert!(appearance.corner_radius > 0.0);
    }
}
