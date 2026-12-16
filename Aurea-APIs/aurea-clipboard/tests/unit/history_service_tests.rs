// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard history service tests
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
use aurea_desktop_api::clipboard::{
    ClipboardContentClassification, ClipboardHistoryPolicy, ClipboardTransferEvent,
    ClipboardTransferSender,
};
use std::time::Duration;

struct HistoryTestSource(Vec<u8>);

impl ClipboardWriteSource for HistoryTestSource {
    fn stream(
        &self,
        _mime_type: &ClipboardMimeType,
        sink: ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        sink.send_chunk(self.0.clone())
    }

    fn history_snapshot(&self) -> Option<Arc<dyn ClipboardWriteSource>> {
        Some(Arc::new(Self(self.0.clone())))
    }
}

fn history_offer() -> ClipboardWriteOffer {
    ClipboardWriteOffer::new_classified(
        vec![ClipboardMimeType::new("text/plain;charset=utf-8").unwrap()],
        ClipboardContentClassification::General,
    )
    .unwrap()
}

fn enabled_session_policy() -> ClipboardHistoryPolicy {
    ClipboardHistoryPolicy {
        enabled: true,
        persist_across_restarts: false,
        maximum_entries: 10,
        maximum_entry_bytes: 4096,
        retention_seconds: 3600,
    }
}

fn wait_for_history(service: &ClipboardService) -> ClipboardHistoryEntry {
    for _ in 0..100 {
        let entries = service
            .history(ClipboardHistoryQuery { before: None, limit: 10 })
            .unwrap();
        if let Some(entry) = entries.into_iter().next() {
            return entry;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("history capture did not complete");
}

fn read_active_text(service: &ClipboardService, offer_id: ClipboardOfferId) -> Vec<u8> {
    let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
    let stream = service.read(offer_id, &mime).unwrap();
    let mut output = Vec::new();
    loop {
        match stream.recv_timeout(Duration::from_secs(1)).unwrap() {
            ClipboardTransferEvent::Chunk(bytes) => output.extend_from_slice(&bytes),
            ClipboardTransferEvent::Finished => return output,
            ClipboardTransferEvent::Failed(error) => panic!("active Clipboard read failed: {error:?}"),
        }
    }
}

#[test]
fn clearing_history_does_not_clear_or_modify_the_live_clipboard_offer() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    service
        .configure_history(
            enabled_session_policy(),
            Arc::new(VolatileClipboardHistoryStore::new()),
        )
        .unwrap();

    let payload = b"live selection survives history cleanup".to_vec();
    let offer_id = ClipboardProvider::write(
        &service,
        history_offer(),
        Arc::new(HistoryTestSource(payload.clone())),
    )
    .unwrap();
    let _entry = wait_for_history(&service);

    service.clear_history().unwrap();

    assert_eq!(service.snapshot().offer.unwrap().id(), offer_id);
    assert!(service
        .history(ClipboardHistoryQuery { before: None, limit: 10 })
        .unwrap()
        .is_empty());
    assert_eq!(read_active_text(&service, offer_id), payload);
}

#[test]
fn disabling_history_keeps_the_current_selection_available_for_paste() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    service
        .configure_history(
            enabled_session_policy(),
            Arc::new(VolatileClipboardHistoryStore::new()),
        )
        .unwrap();

    let payload = b"history preference must not affect live paste".to_vec();
    let offer_id = ClipboardProvider::write(
        &service,
        history_offer(),
        Arc::new(HistoryTestSource(payload.clone())),
    )
    .unwrap();

    service
        .set_history_policy(ClipboardHistoryPolicy {
            enabled: false,
            ..enabled_session_policy()
        })
        .unwrap();

    assert_eq!(service.snapshot().offer.unwrap().id(), offer_id);
    assert_eq!(read_active_text(&service, offer_id), payload);
}
