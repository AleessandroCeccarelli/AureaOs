// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aurea-history-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn history_is_disabled_when_nothing_was_saved() {
    let dir = scratch("none");
    let store = ClipboardHistoryPreferencesStore::at(dir.join("clipboard-history.conf"));
    assert!(!store.load().enabled);
}

#[test]
fn the_choice_survives_a_save_and_load() {
    let dir = scratch("roundtrip");
    let store = ClipboardHistoryPreferencesStore::at(dir.join("aureaos/clipboard-history.conf"));
    store
        .save(ClipboardHistoryPreferences { enabled: true })
        .unwrap();
    assert!(store.load().enabled);
    store
        .save(ClipboardHistoryPreferences { enabled: false })
        .unwrap();
    assert!(!store.load().enabled);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_corrupt_file_falls_back_to_disabled() {
    let dir = scratch("corrupt");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("clipboard-history.conf");
    fs::write(&path, "enabled=maybe\n").unwrap();
    assert!(!ClipboardHistoryPreferencesStore::at(path).load().enabled);
    fs::remove_dir_all(dir).unwrap();
}
