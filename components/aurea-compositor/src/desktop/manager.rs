// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates compositor-side desktop appearance and surface policy.

use super::{
    DesktopBackground, DesktopSnapshot, DesktopSurface, DesktopTheme, WallpaperAsset,
    WallpaperFitMode, WallpaperManager,
};

/// Owns desktop appearance policy consumed by each render frame.
///
/// Output discovery, window management, input and OpenGL ES resource ownership
/// remain outside this manager.
#[derive(Debug, Clone, PartialEq)]
pub struct DesktopManager {
    theme: DesktopTheme,
    background: DesktopBackground,
    wallpapers: [WallpaperManager; crate::window_manager::WindowManager::WORKSPACE_COUNT],
    active_workspace: usize,
}

impl DesktopManager {
    /// Returns the active desktop theme.
    pub const fn theme(&self) -> DesktopTheme {
        self.theme
    }

    /// Changes the theme without overriding an explicitly selected background.
    pub fn set_theme(&mut self, theme: DesktopTheme) {
        self.theme = theme;
    }

    /// Returns the configured background source.
    pub const fn background(&self) -> DesktopBackground {
        self.background
    }

    /// Selects the desktop background source.
    pub fn set_background(&mut self, background: DesktopBackground) {
        self.background = background;
    }

    /// Restores the background associated with the active theme.
    pub fn use_theme_background(&mut self) {
        self.background = DesktopBackground::ThemeDefault;
    }

    /// Returns the wallpaper manager for the active virtual workspace.
    pub fn wallpaper_manager(&self) -> &WallpaperManager {
        &self.wallpapers[self.active_workspace]
    }

    /// Returns mutable access to the active workspace's wallpaper manager.
    pub fn wallpaper_manager_mut(&mut self) -> &mut WallpaperManager {
        &mut self.wallpapers[self.active_workspace]
    }

    /// Selects the wallpaper and fit policy for one virtual workspace.
    pub fn set_workspace_wallpaper(
        &mut self,
        workspace: usize,
        asset: WallpaperAsset,
        fit_mode: WallpaperFitMode,
    ) -> bool {
        let Some(wallpaper) = self.wallpapers.get_mut(workspace) else {
            return false;
        };
        wallpaper.select(asset);
        wallpaper.set_fit_mode(fit_mode);
        true
    }

    /// Applies the startup wallpaper consistently to every virtual workspace.
    pub fn set_initial_wallpaper_for_all(
        &mut self,
        asset: WallpaperAsset,
        fit_mode: WallpaperFitMode,
    ) {
        for wallpaper in &mut self.wallpapers {
            wallpaper.select(asset.clone());
            wallpaper.set_fit_mode(fit_mode);
        }
    }

    /// Changes the active desktop appearance when the window manager switches workspace.
    pub fn switch_workspace(&mut self, workspace: usize) -> bool {
        if workspace >= self.wallpapers.len() {
            return false;
        }
        self.active_workspace = workspace;
        true
    }

    /// Returns the active zero-based virtual workspace.
    pub const fn active_workspace(&self) -> usize {
        self.active_workspace
    }

    /// Captures immutable desktop and wallpaper data for the next render frame.
    pub fn snapshot(&self) -> DesktopSnapshot {
        let color = self.background.resolve(self.theme);
        DesktopSnapshot::new(
            DesktopSurface::new(color),
            self.wallpaper_manager().snapshot(),
        )
    }
}

impl Default for DesktopManager {
    fn default() -> Self {
        Self {
            theme: DesktopTheme::default(),
            background: DesktopBackground::default(),
            wallpapers: std::array::from_fn(|_| WallpaperManager::default()),
            active_workspace: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DesktopBackground, DesktopManager, DesktopTheme};

    #[test]
    fn every_workspace_starts_with_the_same_builtin_wallpaper() {
        let manager = DesktopManager::default();
        for workspace in 0..crate::window_manager::WindowManager::WORKSPACE_COUNT {
            assert_eq!(
                manager.wallpapers[workspace]
                    .selected()
                    .map(|asset| asset.id()),
                Some("aureaos-blue-flow")
            );
        }
    }

    #[test]
    fn wallpaper_selection_is_independent_between_workspaces() {
        use crate::desktop::{WallpaperAsset, WallpaperFitMode};
        let mut manager = DesktopManager::default();
        let custom = WallpaperAsset::from_bytes("workspace-two", b"BM".to_vec()).unwrap();
        assert!(manager.set_workspace_wallpaper(1, custom, WallpaperFitMode::Fit));
        assert_eq!(
            manager.wallpapers[0].selected().map(|asset| asset.id()),
            Some("aureaos-blue-flow")
        );
        assert_eq!(
            manager.wallpapers[1].selected().map(|asset| asset.id()),
            Some("workspace-two")
        );
        assert_eq!(manager.wallpapers[1].fit_mode(), WallpaperFitMode::Fit);
    }

    #[test]
    fn initial_user_wallpaper_is_applied_to_all_workspaces() {
        use crate::desktop::{WallpaperAsset, WallpaperFitMode};
        let mut manager = DesktopManager::default();
        let custom = WallpaperAsset::from_bytes("initial-user-wallpaper", b"BM".to_vec()).unwrap();
        manager.set_initial_wallpaper_for_all(custom, WallpaperFitMode::Center);
        for wallpaper in &manager.wallpapers {
            assert_eq!(
                wallpaper.selected().map(|asset| asset.id()),
                Some("initial-user-wallpaper")
            );
            assert_eq!(wallpaper.fit_mode(), WallpaperFitMode::Center);
        }
    }

    #[test]
    fn workspace_switch_changes_the_wallpaper_in_the_render_snapshot() {
        use crate::desktop::{WallpaperAsset, WallpaperFitMode};
        let mut manager = DesktopManager::default();
        let custom = WallpaperAsset::from_bytes("workspace-three", b"BM".to_vec()).unwrap();
        manager.set_workspace_wallpaper(2, custom, WallpaperFitMode::Fit);
        assert!(manager.switch_workspace(2));
        assert_eq!(manager.active_workspace(), 2);
        assert_eq!(
            manager
                .snapshot()
                .wallpaper()
                .map(|wallpaper| wallpaper.asset().id()),
            Some("workspace-three")
        );
        assert!(!manager.switch_workspace(crate::window_manager::WindowManager::WORKSPACE_COUNT));
    }

    #[test]
    fn default_manager_produces_light_desktop_surface_and_selected_wallpaper() {
        let manager = DesktopManager::default();
        assert_eq!(
            manager.snapshot().surface().background_color(),
            DesktopTheme::Light.desktop_color()
        );
        assert_eq!(
            manager
                .snapshot()
                .wallpaper()
                .map(|wallpaper| wallpaper.asset().id()),
            Some("aureaos-blue-flow")
        );
    }

    #[test]
    fn theme_updates_the_default_background() {
        let mut manager = DesktopManager::default();
        manager.set_theme(DesktopTheme::Dark);
        assert_eq!(
            manager.snapshot().surface().background_color(),
            DesktopTheme::Dark.desktop_color()
        );
    }

    #[test]
    fn custom_background_is_independent_from_theme() {
        let mut manager = DesktopManager::default();
        manager.set_background(DesktopBackground::solid_color([0.1, 0.2, 0.3, 1.0]).unwrap());
        manager.set_theme(DesktopTheme::Dark);
        assert_eq!(
            manager.snapshot().surface().background_color(),
            [0.1, 0.2, 0.3, 1.0]
        );
        manager.use_theme_background();
        assert_eq!(
            manager.snapshot().surface().background_color(),
            DesktopTheme::Dark.desktop_color()
        );
    }
}
