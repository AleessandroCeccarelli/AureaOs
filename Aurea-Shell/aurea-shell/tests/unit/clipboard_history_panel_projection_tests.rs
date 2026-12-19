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
