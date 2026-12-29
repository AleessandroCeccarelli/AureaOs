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

struct FixedSource(&'static [u8]);

impl ClipboardWriteSource for FixedSource {
    fn stream(
        &self,
        _mime_type: &ClipboardMimeType,
        sink: aurea_desktop_api::clipboard::ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        sink.send_chunk(self.0.to_vec())
    }
}

fn mimes(values: &[&str]) -> Vec<ClipboardMimeType> {
    values
        .iter()
        .map(|value| ClipboardMimeType::new(*value).unwrap())
        .collect()
}

#[test]
fn a_native_selection_is_retained_with_its_text_preview() {
    let service = service_with_history(enabled());
    service
        .record_native_selection(
            Arc::new(FixedSource(b"from a window")),
            &mimes(&["text/plain;charset=utf-8", "application/x-unknown"]),
        )
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while listed(&service).is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    let entries = listed(&service);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].text_preview.as_deref(), Some("from a window"));
}

#[test]
fn a_selection_marked_sensitive_is_never_retained() {
    let service = service_with_history(enabled());
    service
        .record_native_selection(
            Arc::new(FixedSource(b"hunter2")),
            &mimes(&["text/plain;charset=utf-8", "x-kde-passwordManagerHint"]),
        )
        .unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert!(listed(&service).is_empty());
}

#[test]
fn a_selection_without_a_retainable_type_is_ignored() {
    let service = service_with_history(enabled());
    service
        .record_native_selection(Arc::new(FixedSource(b"x")), &mimes(&["application/pdf"]))
        .unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert!(listed(&service).is_empty());
}
