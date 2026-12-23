// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! wallpaper policy for the desktop manager.

use super::*;

impl DesktopManager {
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

    /// Returns the number of wallpaper managers owned by the desktop manager.
    pub fn workspace_count(&self) -> usize {
        self.wallpapers.len()
    }

    /// Returns the active zero-based virtual workspace.
    pub const fn active_workspace(&self) -> usize {
        self.active_workspace
    }
}


impl DesktopManager {
    /// Appends a fresh wallpaper manager for a newly created workspace.
    pub(crate) fn append_workspace(&mut self) -> bool {
        if self.wallpapers.len() >= crate::window_manager::WorkspaceRegistry::MAX_WORKSPACES {
            return false;
        }
        self.wallpapers.push(WallpaperManager::default());
        true
    }

    /// Removes one workspace wallpaper and keeps the active index valid.
    pub(crate) fn remove_workspace(&mut self, workspace: usize, replacement: usize) -> bool {
        if self.wallpapers.len() <= crate::window_manager::WorkspaceRegistry::MIN_WORKSPACES
            || workspace >= self.wallpapers.len()
            || replacement >= self.wallpapers.len() - 1
        {
            return false;
        }
        self.wallpapers.remove(workspace);
        self.active_workspace = if self.active_workspace == workspace {
            if replacement > workspace { replacement - 1 } else { replacement }
        } else if self.active_workspace > workspace {
            self.active_workspace - 1
        } else {
            self.active_workspace
        };
        true
    }
}
