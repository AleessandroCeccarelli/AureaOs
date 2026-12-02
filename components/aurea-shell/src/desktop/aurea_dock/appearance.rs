// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Geometry and theme-aware material defaults for the floating dock.

use super::DesktopTheme;

/// Visual and geometric specification in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockAppearance {
    /// Surface opacity in the inclusive range 0.0..=1.0.
    pub surface_opacity: f32,
    /// Neutral, Windows 11-inspired menu-bar tint.
    pub surface_rgb: [u8; 3],
    /// Primary text and icon tint for the active desktop theme.
    pub text_rgb: [u8; 3],
    /// Secondary text tint for labels and supporting information.
    pub secondary_text_rgb: [u8; 3],
    /// Subtle edge color for the dock surface.
    pub border_rgb: [u8; 3],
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

impl DockAppearance {
    /// Resolves dock material and foreground colors from the global desktop theme.
    pub fn for_theme(theme: DesktopTheme) -> Self {
        let (surface_rgb, text_rgb, secondary_text_rgb, border_rgb) = match theme {
            DesktopTheme::Light => (
                [247, 250, 255],
                [18, 26, 36],
                [47, 61, 77],
                [255, 255, 255],
            ),
            DesktopTheme::Dark => (
                [15, 22, 31],
                [237, 243, 255],
                [210, 220, 241],
                [255, 255, 255],
            ),
        };

        Self {
            surface_opacity: 0.58,
            surface_rgb,
            text_rgb,
            secondary_text_rgb,
            border_rgb,
            corner_radius: 22.0,
            surface_height: 68.0,
            launcher_mark_height: 88.0,
            launcher_mark_overhang: 10.0,
            bottom_inset: 0.0,
            quick_launch_well_width: 208.0,
            application_icon_size: 30.0,
            status_icon_size: 20.0,
        }
    }
}

impl Default for DockAppearance {
    fn default() -> Self {
        Self::for_theme(DesktopTheme::Light)
    }
}

#[cfg(test)]
mod tests {
    use super::DockAppearance;
    use crate::desktop::DesktopTheme;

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

    #[test]
    fn light_and_dark_themes_use_matching_surface_and_text_colors() {
        let light = DockAppearance::for_theme(DesktopTheme::Light);
        let dark = DockAppearance::for_theme(DesktopTheme::Dark);

        assert_eq!(light.surface_rgb, [247, 250, 255]);
        assert_eq!(light.text_rgb, [18, 26, 36]);
        assert_eq!(dark.surface_rgb, [15, 22, 31]);
        assert_eq!(dark.text_rgb, [237, 243, 255]);
        assert_eq!(light.corner_radius, dark.corner_radius);
    }
}
