// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Desktop-manager behavior tests.

use super::{DesktopBackground, DesktopManager, DesktopTheme};

#[test]
fn every_workspace_starts_with_the_same_builtin_wallpaper() {
    let manager = DesktopManager::default();
    for wallpaper in &manager.wallpapers {
        assert_eq!(
            wallpaper.selected().map(|asset| asset.id()),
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


#[test]
fn dynamic_workspace_lifecycle_keeps_wallpapers_aligned() {
    let mut manager = DesktopManager::default();
    assert_eq!(manager.workspace_count(), 4);
    assert!(manager.append_workspace());
    assert_eq!(manager.workspace_count(), 5);
    assert!(manager.switch_workspace(4));
    assert!(manager.remove_workspace(1, 3));
    assert_eq!(manager.workspace_count(), 4);
    assert_eq!(manager.active_workspace(), 3);
    assert!(manager.remove_workspace(3, 2));
    assert_eq!(manager.active_workspace(), 2);
    assert_eq!(manager.workspace_count(), 3);
    assert!(manager.remove_workspace(0, 1));
    assert_eq!(manager.active_workspace(), 1);
    assert_eq!(manager.workspace_count(), 2);
    assert!(manager.remove_workspace(1, 0));
    assert_eq!(manager.active_workspace(), 0);
    assert_eq!(manager.workspace_count(), 1);
    assert!(!manager.remove_workspace(0, 0));
}
