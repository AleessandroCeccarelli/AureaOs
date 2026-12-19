// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::desktop::launcher::LauncherApplicationDrag;

#[test]
fn accepts_a_valid_catalog_desktop_entry_id() {
    let drag = LauncherApplicationDrag::begin("org.example.Editor.desktop")
        .expect("valid desktop-entry ID should start a drag");

    assert_eq!(drag.desktop_entry_id(), "org.example.Editor.desktop");
}

#[test]
fn rejects_ids_without_desktop_suffix() {
    assert!(LauncherApplicationDrag::begin("org.example.Editor").is_none());
}

#[test]
fn rejects_paths_whitespace_and_control_characters() {
    for invalid in [
        "../Editor.desktop",
        "/usr/share/applications/editor.desktop",
        "org.example.Editor desktop",
        "org.example.\nEditor.desktop",
    ] {
        assert!(
            LauncherApplicationDrag::begin(invalid).is_none(),
            "{invalid:?}"
        );
    }
}

#[test]
fn rejects_ids_longer_than_freedesktop_limit() {
    let id = format!("{}.desktop", "a".repeat(248));
    assert!(LauncherApplicationDrag::begin(id).is_none());
}

#[test]
fn cancellation_consumes_only_the_drag_source() {
    let drag = LauncherApplicationDrag::begin("org.example.Editor.desktop").unwrap();
    drag.cancel();
}
