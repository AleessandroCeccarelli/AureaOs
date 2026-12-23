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
    wallpapers: Vec<WallpaperManager>,
    active_workspace: usize,
}

mod appearance;
#[cfg(test)]
#[path = "../../tests/unit/desktop_manager/stress.rs"]
mod stress;
#[cfg(test)]
#[path = "../../tests/unit/desktop_manager/tests.rs"]
mod tests;
mod wallpaper;

impl DesktopManager {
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
            wallpapers: (0..crate::window_manager::WorkspaceRegistry::INITIAL_WORKSPACES)
                .map(|_| WallpaperManager::default())
                .collect(),
            active_workspace: 0,
        }
    }
}
