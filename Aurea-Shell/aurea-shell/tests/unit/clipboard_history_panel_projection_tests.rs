// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::clipboard_history::{
    ClipboardHistoryPreferencesStore, ClipboardHistorySession, entry_text, publish_snapshot,
};
use aurea_clipboard::ClipboardService;
use aurea_desktop_api::desktop_interaction::ClipboardHistoryPanelController;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn started(name: &str) -> (ClipboardHistorySession, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("aurea-hpanel-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = ClipboardHistoryPreferencesStore::at(dir.join("clipboard-history.conf"));
    let session = ClipboardHistorySession::start(Arc::new(ClipboardService::new()), store).unwrap();
    (session, dir)
}

#[test]
fn snapshot_is_empty_while_history_is_off_then_lists_text_and_clears() {
    let (session, dir) = started("snap");
    let panel = ClipboardHistoryPanelController::default();
    publish_snapshot(&session, &panel);
    assert!(!panel.snapshot().enabled);

    session.set_enabled(true).unwrap();
    session.service().record_native_text("ciao mondo").unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        publish_snapshot(&session, &panel);
        if !panel.snapshot().entries.is_empty() || Instant::now() > deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let snapshot = panel.snapshot();
    assert!(snapshot.enabled);
    assert_eq!(snapshot.entries[0].preview, "ciao mondo");
    assert_eq!(
        entry_text(&session, snapshot.entries[0].id).unwrap(),
        "ciao mondo"
    );

    session.clear().unwrap();
    publish_snapshot(&session, &panel);
    assert!(panel.snapshot().entries.is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_single_entry_can_be_forgotten_and_the_rest_stays() {
    let (session, dir) = started("forget");
    session.set_enabled(true).unwrap();
    session.service().record_native_text("uno").unwrap();
    session.service().record_native_text("due").unwrap();
    let panel = ClipboardHistoryPanelController::default();
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        publish_snapshot(&session, &panel);
        if panel.snapshot().entries.len() == 2 || Instant::now() > deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let snapshot = panel.snapshot();
    assert_eq!(snapshot.entries.len(), 2);
    let newest = snapshot.entries[0].id;
    session.forget(newest).unwrap();
    publish_snapshot(&session, &panel);
    let remaining = panel.snapshot();
    assert_eq!(remaining.entries.len(), 1);
    assert_ne!(remaining.entries[0].id, newest);
    assert!(session.forget(newest).is_err());
    let _ = std::fs::remove_dir_all(dir);
}

fn wait_for_entries(
    session: &ClipboardHistorySession,
    panel: &ClipboardHistoryPanelController,
    count: usize,
) {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        publish_snapshot(session, panel);
        if panel.snapshot().entries.len() == count || Instant::now() > deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn pinned_entries_come_first_survive_clear_and_search_filters() {
    let (session, dir) = started("pins");
    session.set_enabled(true).unwrap();
    session.service().record_native_text("alpha note").unwrap();
    session.service().record_native_text("beta note").unwrap();
    session.service().record_native_text("gamma").unwrap();
    let panel = ClipboardHistoryPanelController::default();
    wait_for_entries(&session, &panel, 3);
    let oldest = panel.snapshot().entries[2].id;
    session.toggle_pin(oldest).unwrap();
    publish_snapshot(&session, &panel);
    let snapshot = panel.snapshot();
    assert_eq!(snapshot.entries[0].id, oldest);
    assert!(snapshot.entries[0].pinned);
    assert!(!snapshot.entries[1].pinned);

    assert!(panel.set_search_query("NOTE"));
    publish_snapshot(&session, &panel);
    let previews: Vec<_> = panel
        .snapshot()
        .entries
        .into_iter()
        .map(|e| e.preview)
        .collect();
    assert_eq!(previews, ["alpha note", "beta note"]);

    panel.set_search_query("");
    session.clear_unpinned().unwrap();
    publish_snapshot(&session, &panel);
    let left = panel.snapshot().entries;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].id, oldest);

    session.toggle_pin(oldest).unwrap();
    assert!(!session.service().is_history_pinned(oldest));
    let _ = std::fs::remove_dir_all(dir);
}
