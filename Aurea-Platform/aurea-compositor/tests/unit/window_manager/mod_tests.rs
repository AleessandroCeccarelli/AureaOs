// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/window_manager/mod.rs.
use super::WindowManager;

#[test]
fn window_size_is_clamped_to_supported_bounds() {
    assert_eq!(WindowManager::bounded_window_size((1, 1)), (320, 240));
    assert_eq!(
        WindowManager::bounded_window_size((9000, 9000)),
        (3840, 2160)
    );
}

#[test]
fn window_size_preserves_supported_dimensions() {
    assert_eq!(WindowManager::bounded_window_size((1280, 720)), (1280, 720));
}


#[test]
fn dynamic_workspace_lifecycle_keeps_active_index_valid() {
    let mut manager = WindowManager::new();
    assert_eq!(manager.workspace_count(), 4);
    assert_eq!(manager.create_workspace(), Some(4));
    assert_eq!(manager.active_workspace(), 4);
    assert_eq!(manager.workspace_count(), 5);
    assert_eq!(manager.remove_workspace(1), Some(3));
    assert_eq!(manager.workspace_count(), 4);
    assert_eq!(manager.active_workspace(), 3);
    assert_eq!(manager.remove_workspace(3), Some(2));
    assert_eq!(manager.active_workspace(), 2);
}

#[test]
fn dynamic_workspace_lifecycle_respects_limits() {
    let mut manager = WindowManager::new();
    for _ in 0..12 {
        assert!(manager.create_workspace().is_some());
    }
    assert_eq!(manager.workspace_count(), 16);
    assert!(manager.create_workspace().is_none());
    for _ in 0..15 {
        let active = manager.active_workspace();
        assert!(manager.remove_workspace(active).is_some());
    }
    assert_eq!(manager.workspace_count(), 1);
    assert!(manager.remove_workspace(0).is_none());
}
