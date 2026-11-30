// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Selects a still-image desktop wallpaper and exposes immutable snapshots.

use super::{WallpaperAsset, WallpaperFitMode, WallpaperSnapshot};

/// Owns still-image wallpaper selection and output fit policy independently from GPU resources.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WallpaperManager {
    selected: Option<WallpaperAsset>,
    fit_mode: WallpaperFitMode,
}

impl WallpaperManager {
    pub fn with_default_wallpaper() -> Self {
        Self {
            selected: WallpaperAsset::default_wallpaper(),
            fit_mode: WallpaperFitMode::Fill,
        }
    }

    pub fn selected(&self) -> Option<&WallpaperAsset> {
        self.selected.as_ref()
    }

    /// Returns the selected output-local wallpaper fit policy.
    pub const fn fit_mode(&self) -> WallpaperFitMode {
        self.fit_mode
    }

    /// Changes the wallpaper fit policy without replacing the selected asset.
    pub fn set_fit_mode(&mut self, fit_mode: WallpaperFitMode) {
        self.fit_mode = fit_mode;
    }

    pub fn snapshot(&self) -> Option<WallpaperSnapshot> {
        self.selected
            .clone()
            .map(|asset| WallpaperSnapshot::new(asset, self.fit_mode))
    }

    pub fn select(&mut self, asset: WallpaperAsset) {
        self.selected = Some(asset);
    }

    pub fn clear_selection(&mut self) {
        self.selected = None;
    }
}

impl Default for WallpaperManager {
    fn default() -> Self {
        Self::with_default_wallpaper()
    }
}

impl From<WallpaperAsset> for WallpaperManager {
    fn from(asset: WallpaperAsset) -> Self {
        Self {
            selected: Some(asset),
            fit_mode: WallpaperFitMode::Fill,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::WallpaperManager;
    use crate::desktop::{WallpaperAsset, WallpaperFitMode};

    #[test]
    fn default_manager_selects_the_aureaos_wallpaper_and_fill_policy() {
        let manager = WallpaperManager::default();
        assert_eq!(
            manager.selected().map(|asset| asset.id()),
            Some("aureaos-blue-flow")
        );
        assert_eq!(manager.fit_mode(), WallpaperFitMode::Fill);
        assert_eq!(
            manager.snapshot().map(|snapshot| snapshot.fit_mode()),
            Some(WallpaperFitMode::Fill)
        );
    }

    #[test]
    fn manager_accepts_a_user_owned_image_asset() {
        let asset = WallpaperAsset::from_bytes("user-test", b"BM".to_vec()).unwrap();
        let mut manager = WallpaperManager::default();
        manager.select(asset);
        assert_eq!(
            manager.selected().map(|asset| asset.id()),
            Some("user-test")
        );
    }

    #[test]
    fn fit_policy_is_captured_in_the_immutable_snapshot() {
        let mut manager = WallpaperManager::default();
        manager.set_fit_mode(WallpaperFitMode::Fit);

        let snapshot = manager.snapshot().expect("selected wallpaper");
        assert_eq!(snapshot.fit_mode(), WallpaperFitMode::Fit);

        manager.set_fit_mode(WallpaperFitMode::Center);
        assert_eq!(snapshot.fit_mode(), WallpaperFitMode::Fit);
        assert_eq!(
            manager.snapshot().map(|snapshot| snapshot.fit_mode()),
            Some(WallpaperFitMode::Center)
        );
    }

    #[test]
    fn clearing_selection_enables_the_background_fallback() {
        let mut manager = WallpaperManager::default();
        manager.clear_selection();
        assert!(manager.snapshot().is_none());
    }
}
