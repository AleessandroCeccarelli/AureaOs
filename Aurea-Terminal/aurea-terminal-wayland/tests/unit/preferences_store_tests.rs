// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use aurea_terminal_runtime::TerminalCursorStyle;

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aurea-terminal-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn saved_preferences_come_back_and_leave_no_temporary_file() {
    let dir = scratch_dir("store-roundtrip");
    let store = PreferencesStore::at(dir.join("aureaos").join("terminal.conf"));
    let mut preferences = TerminalPreferences::default();
    preferences.set_cursor_style(TerminalCursorStyle::Block);
    preferences.set_font_size_tenths(160);

    store.save(&preferences).unwrap();

    assert_eq!(store.load(), preferences);
    let leftovers: Vec<_> = fs::read_dir(dir.join("aureaos"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(leftovers, vec![std::ffi::OsString::from("terminal.conf")]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_missing_file_loads_the_defaults() {
    let store = PreferencesStore::at(scratch_dir("store-missing").join("terminal.conf"));
    assert_eq!(store.load(), TerminalPreferences::default());
}

#[test]
fn saving_again_replaces_the_previous_content() {
    let dir = scratch_dir("store-replace");
    let store = PreferencesStore::at(dir.join("terminal.conf"));
    let mut first = TerminalPreferences::default();
    first.set_copy_on_select(true);
    store.save(&first).unwrap();
    store.save(&TerminalPreferences::default()).unwrap();
    assert_eq!(store.load(), TerminalPreferences::default());
    let _ = fs::remove_dir_all(dir);
}
