// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Geometry and theme-aware material defaults for the floating dock.

use aurea_desktop_api::appearance::{ColorScheme, SemanticColorRole};
use aurea_human_interfaces::{
    MaterialRole, RadiusRole, RgbaColor, resolve_color, resolve_material, resolve_radius,
};

use crate::desktop::DesktopTheme;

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
    /// Height of the Aurea launcher mark.
    pub launcher_mark_height: f32,
    /// Reserved vertical offset for the launcher mark.
    pub launcher_mark_overhang: f32,
    /// Inset from the output bottom edge; zero for the edge-to-edge shelf.
    pub bottom_inset: f32,
    /// Width of the quick-launch icon well.
    pub quick_launch_well_width: f32,
    /// Compact, non-interactive Quick Launch icon size.
    pub quick_launch_icon_size: f32,
    /// Larger icon size for live running-application entries.
    pub running_application_icon_size: f32,
    /// System status icon size.
    pub status_icon_size: f32,
}

impl DockAppearance {
    /// Minimum WCAG AA contrast ratio used for ordinary Dock text.
    pub const MINIMUM_TEXT_CONTRAST: f32 = 4.5;

    /// Resolves shared Dock colors and material from Human Interfaces.
    ///
    /// Only Dock-specific layout geometry lives here. Colors, translucency,
    /// borders and corner radius are consumed from the system-wide contract,
    /// so the shell cannot drift away from the rest of the desktop.
    pub fn for_theme(theme: DesktopTheme) -> Self {
        let scheme = match theme {
            DesktopTheme::Light => ColorScheme::Light,
            DesktopTheme::Dark => ColorScheme::Dark,
        };
        let material = resolve_material(MaterialRole::Dock, scheme)
            .expect("canonical Dock material tokens must resolve");
        let surface = material
            .fill
            .expect("canonical Dock material must define a fill");
        let border = material
            .border
            .expect("canonical Dock material must define a border");
        let text = resolve_color(SemanticColorRole::PrimaryText, scheme)
            .expect("canonical primary text token must resolve");
        let secondary_text = resolve_color(SemanticColorRole::SecondaryText, scheme)
            .expect("canonical secondary text token must resolve");

        Self {
            surface_opacity: f32::from(surface.alpha) / 255.0,
            surface_rgb: rgb(surface),
            text_rgb: rgb(text),
            secondary_text_rgb: rgb(secondary_text),
            border_rgb: rgb(border),
            corner_radius: material
                .radius_px
                .or_else(|| resolve_radius(RadiusRole::Dock))
                .expect("canonical Dock radius token must resolve"),
            surface_height: 68.0,
            launcher_mark_height: 88.0,
            launcher_mark_overhang: 10.0,
            bottom_inset: 12.0,
            quick_launch_well_width: 208.0,
            quick_launch_icon_size: 26.0,
            running_application_icon_size: 40.0,
            status_icon_size: 20.0,
        }
    }

    /// Raises surface opacity only as much as needed to preserve text contrast
    /// over the sampled wallpaper color. The returned value never weakens the
    /// configured base material and always stays within the valid alpha range.
    pub fn opacity_for_wallpaper(self, wallpaper_rgb: [u8; 3]) -> f32 {
        if self.has_required_contrast(wallpaper_rgb, self.surface_opacity) {
            return self.surface_opacity;
        }

        let mut low = self.surface_opacity.clamp(0.0, 1.0);
        let mut high = 1.0_f32;
        for _ in 0..24 {
            let midpoint = (low + high) / 2.0;
            if self.has_required_contrast(wallpaper_rgb, midpoint) {
                high = midpoint;
            } else {
                low = midpoint;
            }
        }
        high
    }

    fn has_required_contrast(self, wallpaper_rgb: [u8; 3], opacity: f32) -> bool {
        let surface = composite_rgb(self.surface_rgb, wallpaper_rgb, opacity);
        contrast_ratio(surface, self.text_rgb) >= Self::MINIMUM_TEXT_CONTRAST
            && contrast_ratio(surface, self.secondary_text_rgb) >= Self::MINIMUM_TEXT_CONTRAST
    }
}

fn rgb(color: RgbaColor) -> [u8; 3] {
    [color.red, color.green, color.blue]
}

fn composite_rgb(surface: [u8; 3], wallpaper: [u8; 3], opacity: f32) -> [u8; 3] {
    let alpha = opacity.clamp(0.0, 1.0);
    std::array::from_fn(|index| {
        (f32::from(surface[index]) * alpha + f32::from(wallpaper[index]) * (1.0 - alpha)).round()
            as u8
    })
}

fn relative_luminance(rgb: [u8; 3]) -> f32 {
    let linear = rgb.map(|channel| {
        let value = f32::from(channel) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
}

fn contrast_ratio(first: [u8; 3], second: [u8; 3]) -> f32 {
    let first = relative_luminance(first);
    let second = relative_luminance(second);
    let lighter = first.max(second);
    let darker = first.min(second);
    (lighter + 0.05) / (darker + 0.05)
}

impl Default for DockAppearance {
    fn default() -> Self {
        Self::for_theme(DesktopTheme::Light)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/desktop/dock/appearance_tests.rs"]
mod tests;
