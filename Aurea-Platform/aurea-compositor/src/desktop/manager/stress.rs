// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Deterministic stress scenarios for desktop appearance and workspace policy.

use super::*;
use crate::desktop::{WallpaperAsset, WallpaperFitMode};

#[test]
fn workspace_switch_and_snapshot_remain_consistent_under_repetition() {
    let mut manager = DesktopManager::default();
    let wallpaper = WallpaperAsset::from_bytes("stress-wallpaper", b"BM".to_vec())
        .expect("bounded test wallpaper");

    assert!(manager.set_workspace_wallpaper(2, wallpaper, WallpaperFitMode::Fit));
    for cycle in 0..20_000_usize {
        let workspace = cycle % crate::window_manager::WindowManager::WORKSPACE_COUNT;
        assert!(manager.switch_workspace(workspace));
        assert_eq!(manager.active_workspace(), workspace);
        let snapshot = manager.snapshot();
        if workspace == 2 {
            assert_eq!(
                snapshot.wallpaper().map(|item| item.asset().id()),
                Some("stress-wallpaper")
            );
            assert_eq!(
                snapshot.wallpaper().map(|item| item.fit_mode()),
                Some(WallpaperFitMode::Fit)
            );
        } else {
            assert_eq!(
                snapshot.wallpaper().map(|item| item.asset().id()),
                Some("aureaos-blue-flow")
            );
        }
    }

    assert!(!manager.switch_workspace(crate::window_manager::WindowManager::WORKSPACE_COUNT));
    assert_eq!(manager.active_workspace(), 3);
}

#[test]
fn appearance_changes_do_not_overwrite_explicit_background_during_workspace_churn() {
    let mut manager = DesktopManager::default();
    let custom =
        DesktopBackground::solid_color([0.12, 0.24, 0.36, 1.0]).expect("valid custom background");

    manager.set_background(custom);
    for cycle in 0..10_000_usize {
        manager.set_theme(if cycle % 2 == 0 {
            DesktopTheme::Dark
        } else {
            DesktopTheme::Light
        });
        assert!(
            manager.switch_workspace(cycle % crate::window_manager::WindowManager::WORKSPACE_COUNT)
        );
        assert_eq!(
            manager.snapshot().surface().background_color(),
            [0.12, 0.24, 0.36, 1.0]
        );
    }

    manager.use_theme_background();
    manager.set_theme(DesktopTheme::Dark);
    assert_eq!(
        manager.snapshot().surface().background_color(),
        DesktopTheme::Dark.desktop_color()
    );
}
