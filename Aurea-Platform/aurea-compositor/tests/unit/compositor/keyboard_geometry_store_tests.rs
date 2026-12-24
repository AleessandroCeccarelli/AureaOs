// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use super::KeyboardGeometryStore;
use aurea_desktop_api::input::keyboard::KeyboardGeometry;

#[test]
fn persists_and_restores_geometry_for_a_stable_device_identity() {
    let directory = std::env::temp_dir().join(format!(
        "aurea-keyboard-geometry-{}-{}",
        std::process::id(),
        std::thread::current().name().unwrap_or("test")
    ));
    let path = directory.join("keyboards.toml");
    let _ = std::fs::remove_dir_all(&directory);

    let mut store = KeyboardGeometryStore::with_path(path.clone());
    store
        .set("keyboard:test-device".to_owned(), KeyboardGeometry::Iso)
        .unwrap();

    let restored = KeyboardGeometryStore::with_path(path);
    assert_eq!(
        restored.get("keyboard:test-device"),
        Some(KeyboardGeometry::Iso)
    );
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn does_not_persist_unknown_geometry() {
    let directory = std::env::temp_dir().join(format!(
        "aurea-keyboard-geometry-unknown-{}",
        std::process::id()
    ));
    let path = directory.join("keyboards.toml");
    let _ = std::fs::remove_dir_all(&directory);

    let mut store = KeyboardGeometryStore::with_path(path.clone());
    assert!(
        store
            .set("keyboard:test-device".to_owned(), KeyboardGeometry::Unknown)
            .is_err()
    );
    assert!(!path.exists());
    let _ = std::fs::remove_dir_all(directory);
}
