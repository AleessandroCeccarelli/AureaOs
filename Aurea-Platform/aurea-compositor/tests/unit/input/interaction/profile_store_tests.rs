// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from input/interaction/profile_store.rs.
use super::GestureProfileStore;
use crate::input::interaction::GestureProfile;
use std::{fs, path::PathBuf};

fn test_path(suffix: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "aurea-gesture-profiles-{}-{suffix}.toml",
        std::process::id()
    ))
}

#[test]
fn profiles_survive_store_recreation_and_remain_device_scoped() {
    let path = test_path("roundtrip");
    let _ = fs::remove_file(&path);
    let mut first = GestureProfileStore::with_path(path.clone());
    let default = GestureProfile::default();
    let mut custom = default.clone();
    custom.workspace_swipe_fingers = 4;
    custom.horizontal_threshold = 72.0;

    first.set("tablet-a".into(), default.clone()).unwrap();
    first.set("touchpad-b".into(), custom.clone()).unwrap();

    let second = GestureProfileStore::with_path(path.clone());
    assert_eq!(second.get("tablet-a"), Some(default));
    assert_eq!(second.get("touchpad-b"), Some(custom));
    let _ = fs::remove_file(path);
}

#[test]
fn invalid_profiles_are_rejected_without_changing_previous_values() {
    let path = test_path("invalid-update");
    let _ = fs::remove_file(&path);
    let mut store = GestureProfileStore::with_path(path.clone());
    let original = GestureProfile::default();
    store.set("physical-a".into(), original.clone()).unwrap();

    let mut invalid = original.clone();
    invalid.pinch_scale_threshold = f64::NAN;
    assert!(store.set("physical-a".into(), invalid).is_err());
    assert_eq!(store.get("physical-a"), Some(original));
    let _ = fs::remove_file(path);
}

#[test]
fn malformed_profile_file_is_preserved_and_opened_read_only() {
    let path = test_path("malformed");
    let original = "this is not valid TOML = [";
    fs::write(&path, original).unwrap();

    let mut store = GestureProfileStore::with_path(path.clone());
    assert!(
        store
            .set("physical-a".into(), GestureProfile::default())
            .is_err()
    );
    assert_eq!(store.get("physical-a"), None);
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    let _ = fs::remove_file(path);
}

#[test]
fn future_profile_format_is_not_overwritten() {
    let path = test_path("future");
    let original = "format_version = 99\n[devices]\n";
    fs::write(&path, original).unwrap();

    let mut store = GestureProfileStore::with_path(path.clone());
    assert!(
        store
            .set("physical-a".into(), GestureProfile::default())
            .is_err()
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    let _ = fs::remove_file(path);
}
