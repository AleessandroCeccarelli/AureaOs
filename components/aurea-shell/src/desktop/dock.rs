// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS floating dock policy, geometry and visual design tokens.
//!
//! This module deliberately contains presentation policy only. Window
//! discovery, preview capture and GLES rendering belong to their respective
//! compositor services and must consume these stable shell-level definitions.

/// User-selected dock visibility behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DockMode {
    /// Hide the dock while a window is fullscreen; otherwise keep it visible.
    #[default]
    Intelligent,
    /// Keep the dock visible, including above fullscreen windows.
    AlwaysVisible,
    /// Hide the dock until the pointer or keyboard explicitly reveals it.
    AutoHide,
}

/// Logical section of the AureaOS dock, ordered from left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DockSection {
    /// Oversized AureaOS mark and launcher entry point.
    Launcher,
    /// Pinned system applications: Store, Files, Browser and Mail.
    QuickLaunch,
    /// Running application windows and their live previews.
    RunningApplications,
    /// Clock, network and connected-device indicators.
    SystemStatus,
}

/// Stable identifiers for the four initial quick-launch entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuickLaunchApp {
    Store,
    FileManager,
    Browser,
    Mail,
}

/// Visual and geometric specification for the floating dock.
///
/// Values are expressed in logical pixels unless explicitly described as a
/// fraction. The dock spans the output width while its translucent surface
/// floats over the wallpaper with rounded (not bevelled) corners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockAppearance {
    /// Surface opacity in the inclusive range 0.0..=1.0.
    pub surface_opacity: f32,
    /// Windows 11-inspired neutral menu-bar surface tint.
    pub surface_rgb: [u8; 3],
    /// Corner radius in logical pixels; no chamfered or bevelled corners.
    pub corner_radius: f32,
    /// Height of the dock surface, excluding the protruding Aurea mark.
    pub surface_height: f32,
    /// Height of the oversized Aurea mark.
    pub launcher_mark_height: f32,
    /// Launcher mark's protrusion above and below the dock surface.
    pub launcher_mark_overhang: f32,
    /// Gap between the floating surface and the bottom output edge.
    pub bottom_inset: f32,
    /// Width of the quick-launch icon well.
    pub quick_launch_well_width: f32,
    /// Icon size for pinned and running applications.
    pub application_icon_size: f32,
    /// Icon size for system status indicators.
    pub status_icon_size: f32,
}

impl Default for DockAppearance {
    fn default() -> Self {
        Self {
            surface_opacity: 0.78,
            surface_rgb: [ thirty_two(), thirty_two(), thirty_two() ],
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

const fn thirty_two() -> u8 {
    32
}

/// Tracks dock visibility independently from the renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DockState {
    mode: DockMode,
    keyboard_revealed: bool,
}

impl DockState {
    pub fn mode(&self) -> DockMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: DockMode) {
        self.mode = mode;
        if mode != DockMode::AutoHide {
            self.keyboard_revealed = false;
        }
    }

    pub fn reveal_for_keyboard(&mut self, revealed: bool) {
        self.keyboard_revealed = revealed;
    }

    /// Determines visibility using the selected policy and current interaction.
    ///
    /// This compatibility entry point represents a non-fullscreen desktop.
    pub fn is_visible(&self, pointer_at_screen_edge: bool, pointer_over_dock: bool) -> bool {
        self.is_visible_for_layout(false, pointer_at_screen_edge, pointer_over_dock)
    }

    /// Determines visibility while accounting for fullscreen applications.
    pub fn is_visible_for_layout(
        &self,
        fullscreen_window: bool,
        pointer_at_screen_edge: bool,
        pointer_over_dock: bool,
    ) -> bool {
        match self.mode {
            DockMode::AlwaysVisible => true,
            DockMode::Intelligent => !fullscreen_window,
            DockMode::AutoHide => {
                self.keyboard_revealed || pointer_at_screen_edge || pointer_over_dock
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DockAppearance, DockMode, DockSection, DockState, QuickLaunchApp};

    #[test]
    fn dock_is_visible_by_default_on_the_desktop() {
        assert!(DockState::default().is_visible(false, false));
    }

    #[test]
    fn intelligent_mode_retracts_for_fullscreen_windows() {
        let dock = DockState::default();
        assert!(!dock.is_visible_for_layout(true, false, false));
        assert!(dock.is_visible_for_layout(false, false, false));
    }

    #[test]
    fn always_visible_mode_stays_above_fullscreen_windows() {
        let mut dock = DockState::default();
        dock.set_mode(DockMode::AlwaysVisible);
        assert!(dock.is_visible_for_layout(true, false, false));
    }

    #[test]
    fn auto_hide_requires_an_explicit_reveal() {
        let mut dock = DockState::default();
        dock.set_mode(DockMode::AutoHide);
        assert!(!dock.is_visible_for_layout(false, false, false));
        assert!(dock.is_visible_for_layout(false, true, false));
        assert!(dock.is_visible_for_layout(false, false, true));
    }

    #[test]
    fn keyboard_reveal_keeps_auto_hidden_dock_visible() {
        let mut dock = DockState::default();
        dock.set_mode(DockMode::AutoHide);
        dock.reveal_for_keyboard(true);
        assert!(dock.is_visible_for_layout(false, false, false));
    }

    #[test]
    fn changing_away_from_auto_hide_clears_keyboard_reveal() {
        let mut dock = DockState::default();
        dock.set_mode(DockMode::AutoHide);
        dock.reveal_for_keyboard(true);
        dock.set_mode(DockMode::Intelligent);
        assert!(!dock.is_visible_for_layout(true, false, false));
    }

    #[test]
    fn appearance_keeps_launcher_mark_larger_than_application_icons() {
        let appearance = DockAppearance::default();
        assert!(appearance.launcher_mark_height > appearance.surface_height);
        assert!(appearance.application_icon_size < appearance.launcher_mark_height);
        assert!(appearance.corner_radius > 0.0);
        assert!((0.0..=1.0).contains(&appearance.surface_opacity));
    }

    #[test]
    fn dock_sections_and_quick_launch_entries_are_explicit() {
        assert_eq!(DockSection::Launcher, DockSection::Launcher);
        assert_eq!(QuickLaunchApp::Store, QuickLaunchApp::Store);
        assert_eq!(QuickLaunchApp::FileManager, QuickLaunchApp::FileManager);
        assert_eq!(QuickLaunchApp::Browser, QuickLaunchApp::Browser);
        assert_eq!(QuickLaunchApp::Mail, QuickLaunchApp::Mail);
    }
}
