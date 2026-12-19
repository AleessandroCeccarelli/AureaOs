// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
use std::time::{Duration, Instant};

fn enabled() -> ClipboardHistoryPolicy {
    ClipboardHistoryPolicy {
        enabled: true,
        ..ClipboardHistoryPolicy::default()
    }
}

fn service_with_history(policy: ClipboardHistoryPolicy) -> ClipboardService {
    let service = ClipboardService::new();
    let engine =
        ClipboardHistoryEngine::new(policy, Arc::new(VolatileClipboardHistoryStore::new()))
            .unwrap();
    service.attach_history_engine(engine).unwrap();
    service
}

fn listed(service: &ClipboardService) -> Vec<aurea_desktop_api::clipboard::ClipboardHistoryEntry> {
    service
        .history(aurea_desktop_api::clipboard::ClipboardHistoryQuery {
            before: None,
            limit: 10,
        })
        .unwrap()
}

#[test]
fn native_text_is_retained_when_history_is_enabled() {
    let service = service_with_history(enabled());
    assert!(service.history_capture_enabled());
    service.record_native_text("copied in another app").unwrap();

    let deadline = Instant::now() + Duration::from_secs(3);
    while listed(&service).is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    let entries = listed(&service);
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries[0].text_preview.as_deref(),
        Some("copied in another app")
    );
}

#[test]
fn nothing_is_retained_while_history_is_disabled() {
    let service = service_with_history(ClipboardHistoryPolicy::default());
    assert!(!service.history_capture_enabled());
    service.record_native_text("secret-ish").unwrap();
    std::thread::sleep(Duration::from_millis(150));
    assert!(listed(&service).is_empty());
}

#[test]
fn enabling_the_policy_at_runtime_starts_capturing() {
    let service = service_with_history(ClipboardHistoryPolicy::default());
    service.set_history_policy(enabled()).unwrap();
    assert!(service.history_capture_enabled());
    service.record_native_text("now captured").unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while listed(&service).is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(listed(&service).len(), 1);
}

#[test]
fn a_service_without_an_engine_reports_history_unavailable() {
    let service = ClipboardService::new();
    assert!(!service.history_capture_enabled());
    assert_eq!(
        service.set_history_policy(enabled()),
        Err(ClipboardError::ProviderUnavailable)
    );
}
