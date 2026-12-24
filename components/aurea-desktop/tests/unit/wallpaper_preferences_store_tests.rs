// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from components/aurea-desktop/src/wallpaper_preferences_store.rs.
use super::{
    parse_preferences, parse_workspace_preferences, parse_workspace_registry,
    parse_workspace_tiling,
};
use aurea_desktop_api::desktop::WallpaperScaleMode;
use aurea_desktop_api::tiling::{TilingAxis, TilingMode};

#[test]
fn workspace_preferences_are_independent_and_round_trip_escaped_paths() {
    let content = "workspace.0.path=/wallpapers/one.jpg\nworkspace.0.mode=fill\nworkspace.1.path=/wallpapers/two\\\night.jpg\nworkspace.1.mode=fit\nworkspace.2.path=\nworkspace.2.mode=center\nworkspace.3.path=/wallpapers/four.jpg\nworkspace.3.mode=stretch\n";
    let preferences = parse_workspace_preferences(content).unwrap();
    assert_eq!(preferences[0].image_path(), Some("/wallpapers/one.jpg"));
    assert_eq!(
        preferences[1].image_path(),
        Some("/wallpapers/two\night.jpg")
    );
    assert_eq!(preferences[1].scale_mode(), WallpaperScaleMode::Fit);
    assert_eq!(preferences[2].image_path(), None);
    assert_eq!(preferences[3].scale_mode(), WallpaperScaleMode::Stretch);
}

#[test]
fn workspace_parser_rejects_missing_and_duplicate_fields() {
    assert!(parse_workspace_preferences("workspace.0.path=/one.jpg\n").is_none());
    assert!(
        parse_workspace_preferences(
            "workspace.0.path=/one.jpg\nworkspace.0.path=/two.jpg\nworkspace.0.mode=fill\n"
        )
        .is_none()
    );
}

#[test]
fn legacy_preferences_are_applied_to_all_workspaces() {
    let preferences = parse_workspace_preferences("path=/legacy.jpg\nmode=fit\n").unwrap();
    assert!(
        preferences
            .iter()
            .all(|entry| entry.image_path() == Some("/legacy.jpg"))
    );
    assert!(
        preferences
            .iter()
            .all(|entry| entry.scale_mode() == WallpaperScaleMode::Fit)
    );
}

#[test]
fn round_trip_parser_accepts_paths_and_modes() {
    let path = "/home/user/My\nWallpapers/image.jpg";
    let content = format!("path={}\nmode=fit\n", super::encode_path(path));
    let preferences = parse_preferences(&content).unwrap();
    assert_eq!(
        preferences.image_path(),
        Some("/home/user/My\nWallpapers/image.jpg")
    );
    assert_eq!(preferences.scale_mode(), WallpaperScaleMode::Fit);
}

#[test]
fn path_escaping_round_trips_backslashes_and_literal_escape_sequences() {
    let path = "/home/user/Pictures\notes\nwallpaper.jpg";
    let mut escaped = String::new();
    for character in path.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\n"),
            other => escaped.push(other),
        }
    }
    let content = format!("path={escaped}\nmode=fill\n");
    let preferences = parse_preferences(&content).unwrap();
    assert_eq!(preferences.image_path(), Some(path));
}

#[test]
fn rejects_unknown_keys_and_modes() {
    assert!(parse_preferences("path=/tmp/a.jpg\nmode=video\n").is_none());
    assert!(parse_preferences("path=/tmp/a.jpg\nmode=fill\nextra=x\n").is_none());
    assert!(parse_preferences("path=/tmp/a.jpg\\q\nmode=fill\n").is_none());
}

#[test]
fn dynamic_workspace_parser_accepts_sixteen_and_rejects_gaps_or_overflow() {
    let mut content = String::new();
    for index in 0..16 {
        content.push_str(&format!("workspace.{index}.path=/wallpapers/{index}.jpg\n"));
        content.push_str(&format!("workspace.{index}.mode=fill\n"));
    }
    let preferences = parse_workspace_preferences(&content).unwrap();
    assert_eq!(preferences.len(), 16);
    assert_eq!(preferences[15].image_path(), Some("/wallpapers/15.jpg"));
    assert!(parse_workspace_preferences(
        "workspace.0.path=/one.jpg\nworkspace.0.mode=fill\nworkspace.2.path=/three.jpg\nworkspace.2.mode=fit\n"
    ).is_none());
    assert!(
        parse_workspace_preferences("workspace.16.path=/overflow.jpg\nworkspace.16.mode=fill\n")
            .is_none()
    );
}

#[test]
fn workspace_registry_parser_preserves_stable_order_and_active_id() {
    let (ids, active, next) = parse_workspace_registry(
        "AUREAOS-WORKSPACES\t1\nactive=42\nnext=55\nworkspace=7\nworkspace=42\nworkspace=19\n",
    )
    .unwrap();
    assert_eq!(ids, vec![7, 42, 19]);
    assert_eq!(active, 42);
    assert_eq!(next, 55);
}

#[test]
fn workspace_registry_parser_rejects_duplicate_or_unknown_ids() {
    assert!(
        parse_workspace_registry(
            "AUREAOS-WORKSPACES\t1\nactive=1\nnext=2\nworkspace=1\nworkspace=1\n"
        )
        .is_none()
    );
    assert!(
        parse_workspace_registry(
            "AUREAOS-WORKSPACES\t1\nactive=3\nnext=4\nworkspace=1\nworkspace=2\n"
        )
        .is_none()
    );
    assert!(
        parse_workspace_registry("AUREAOS-WORKSPACES\t1\nactive=1\nnext=2\nworkspace=0\n")
            .is_none()
    );
}

#[test]
fn workspace_tiling_parser_preserves_stable_ids_and_all_settings() {
    let content = "AUREAOS-WORKSPACE-TILING\t1\nworkspace\t42\tmanual\tvertical\t650\t12\t1\nworkspace\t7\tstacking\thorizontal\t500\t4\t0\n";
    let preferences = parse_workspace_tiling(content).unwrap();
    assert_eq!(preferences.len(), 2);
    assert_eq!(preferences[0].workspace_id, 42);
    assert_eq!(preferences[0].settings.mode, TilingMode::Manual);
    assert_eq!(preferences[0].settings.axis, TilingAxis::Vertical);
    assert_eq!(preferences[0].settings.master_ratio, 650);
    assert_eq!(preferences[0].settings.gap, 12);
    assert!(preferences[0].automatic_enabled);
    assert_eq!(preferences[1].workspace_id, 7);
    assert_eq!(preferences[1].settings.mode, TilingMode::Stacking);
    assert!(!preferences[1].automatic_enabled);
}

#[test]
fn workspace_tiling_parser_rejects_duplicate_ids_and_invalid_values() {
    assert!(parse_workspace_tiling(
        "AUREAOS-WORKSPACE-TILING\t1\nworkspace\t1\tmanual\thorizontal\t500\t8\t0\nworkspace\t1\tfloating\tvertical\t500\t8\t1\n"
    ).is_none());
    assert!(
        parse_workspace_tiling(
            "AUREAOS-WORKSPACE-TILING\t1\nworkspace\t1\tmanual\thorizontal\t99\t8\t0\n"
        )
        .is_none()
    );
    assert!(
        parse_workspace_tiling(
            "AUREAOS-WORKSPACE-TILING\t1\nworkspace\t1\tmanual\tdiagonal\t500\t8\t0\n"
        )
        .is_none()
    );
    assert!(
        parse_workspace_tiling(
            "AUREAOS-WORKSPACE-TILING\t1\nworkspace\t1\tmanual\thorizontal\t500\t8\t2\n"
        )
        .is_none()
    );
}
