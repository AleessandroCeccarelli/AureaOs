// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/window_management.rs.
use super::*;

#[test]
fn snap_and_tiling_have_independent_defaults() {
    let controller = WindowManagementSettingsController::default();
    assert_eq!(
        controller.snapshot(),
        WindowManagementPreferences {
            snap_enabled: true,
            automatic_tiling_enabled: vec![false; 4],
        }
    );
}

#[test]
fn changing_snap_does_not_change_automatic_tiling() {
    let controller = WindowManagementSettingsController::default();
    controller.set_snap_enabled(false);
    assert_eq!(
        controller.snapshot(),
        WindowManagementPreferences {
            snap_enabled: false,
            automatic_tiling_enabled: vec![false; 4],
        }
    );
}

#[test]
fn changing_tiling_does_not_change_snap() {
    let controller = WindowManagementSettingsController::default();
    assert!(controller.set_automatic_tiling_enabled(0, true));
    assert_eq!(
        controller.snapshot(),
        WindowManagementPreferences {
            snap_enabled: true,
            automatic_tiling_enabled: vec![true, false, false, false],
        }
    );
}

#[test]
fn revision_changes_only_when_a_preference_changes() {
    let controller = WindowManagementSettingsController::default();
    assert_eq!(controller.revision(), 0);
    controller.set_snap_enabled(true);
    assert_eq!(controller.revision(), 0);
    controller.set_snap_enabled(false);
    assert_eq!(controller.revision(), 1);
    assert!(controller.set_automatic_tiling_enabled(0, true));
    assert_eq!(controller.revision(), 2);
    assert!(!controller.set_automatic_tiling_enabled(4, true));
}

#[test]
fn workspace_preferences_can_be_appended_and_removed_without_reordering_survivors() {
    let controller = WindowManagementSettingsController::default();
    controller.set_automatic_tiling_enabled(1, true);
    controller.append_workspace();
    assert_eq!(controller.snapshot().automatic_tiling_enabled.len(), 5);
    assert!(controller.remove_workspace(0));
    let snapshot = controller.snapshot();
    assert_eq!(
        snapshot.automatic_tiling_enabled,
        vec![true, false, false, false]
    );
    assert!(!controller.remove_workspace(99));
}
