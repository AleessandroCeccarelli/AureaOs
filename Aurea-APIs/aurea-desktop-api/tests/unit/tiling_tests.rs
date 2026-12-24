// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/tiling.rs.
use super::*;

#[test]
fn settings_validate_ratio_gap_and_workspace() {
    assert!(
        WorkspaceTilingSettings::new(TilingMode::Manual, TilingAxis::Vertical, 650, 12).is_some()
    );
    assert!(
        WorkspaceTilingSettings::new(TilingMode::Manual, TilingAxis::Vertical, 99, 12).is_none()
    );
    assert!(
        WorkspaceTilingSettings::new(TilingMode::Manual, TilingAxis::Vertical, 901, 12).is_none()
    );
    assert!(
        WorkspaceTilingSettings::new(TilingMode::Manual, TilingAxis::Vertical, 650, 129).is_none()
    );
    let controller = TilingSettingsController::default();
    assert!(!controller.set_workspace(4, WorkspaceTilingSettings::default()));
}

#[test]
fn controller_publishes_only_changed_preferences() {
    let controller = TilingSettingsController::default();
    let initial = controller.revision();
    let settings =
        WorkspaceTilingSettings::new(TilingMode::Automatic, TilingAxis::Horizontal, 600, 10)
            .unwrap();
    assert!(controller.set_workspace(0, settings));
    assert_eq!(controller.revision(), initial + 1);
    assert_eq!(controller.snapshot()[0], settings);
    assert!(controller.set_workspace(0, settings));
    assert_eq!(controller.revision(), initial + 1);
}

#[test]
fn workspace_lifecycle_keeps_tiling_and_automatic_preferences_aligned() {
    let controller = TilingSettingsController::default();
    assert!(controller.append_workspace());
    assert_eq!(controller.snapshot().len(), 5);
    assert_eq!(
        controller
            .window_management()
            .snapshot()
            .automatic_tiling_enabled
            .len(),
        5
    );
    let custom =
        WorkspaceTilingSettings::new(TilingMode::Manual, TilingAxis::Vertical, 700, 16).unwrap();
    assert!(controller.set_workspace(2, custom));
    assert!(controller.remove_workspace(1));
    assert_eq!(controller.snapshot().len(), 4);
    assert_eq!(controller.snapshot()[1], custom);
    assert_eq!(
        controller
            .window_management()
            .snapshot()
            .automatic_tiling_enabled
            .len(),
        4
    );
    for _ in 0..12 {
        assert!(controller.append_workspace());
    }
    assert!(!controller.append_workspace());
}
