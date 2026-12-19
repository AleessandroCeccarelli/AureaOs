// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
use std::time::{Duration, Instant};

fn session(
    name: &str,
) -> (
    ClipboardHistorySession,
    Arc<ClipboardService>,
    std::path::PathBuf,
) {
    let dir = std::env::temp_dir().join(format!("aurea-hsession-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let service = Arc::new(ClipboardService::new());
    let store = ClipboardHistoryPreferencesStore::at(dir.join("clipboard-history.conf"));
    let session = ClipboardHistorySession::start(Arc::clone(&service), store).unwrap();
    (session, service, dir)
}

fn entries(service: &ClipboardService) -> usize {
    service
        .history(aurea_desktop_api::clipboard::ClipboardHistoryQuery {
            before: None,
            limit: 10,
        })
        .map(|list| list.len())
        .unwrap_or(0)
}

#[test]
fn a_fresh_session_keeps_nothing_until_the_user_opts_in() {
    let (session, service, dir) = session("optin");
    assert!(!session.enabled());
    assert!(!service.history_capture_enabled());
    service.record_native_text("ignored").unwrap();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(entries(&service), 0);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn enabling_keeps_copies_and_disabling_forgets_them() {
    let (session, service, dir) = session("toggle");
    session.set_enabled(true).unwrap();
    assert!(session.enabled());
    service.record_native_text("keep me").unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while entries(&service) == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(entries(&service), 1);

    session.set_enabled(false).unwrap();
    assert!(!session.enabled());
    assert_eq!(entries(&service), 0);
    let _ = std::fs::remove_dir_all(dir);
}
