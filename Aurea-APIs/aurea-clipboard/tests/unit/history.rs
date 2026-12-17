// SPDX-License-Identifier: GPL-3.0-or-later
// Focused Clipboard service tests: history.
use super::*;

#[test]
fn history_worker_captures_only_from_a_stable_source_snapshot() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let (inserted, receiver) = mpsc::channel();
    let store = Arc::new(RecordingHistoryStore {
        inserted,
        next_id: AtomicU64::new(1),
    });
    service
        .configure_history(enabled_history_policy(), store)
        .unwrap();

    service
        .write(offer(), Arc::new(BytesSource(b"captured history".to_vec())))
        .unwrap();

    let entry = receiver.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(entry.representations.len(), 1);
    assert_eq!(entry.representations[0].payload, b"captured history");
    assert_eq!(entry.text_preview.as_deref(), Some("captured history"));
}

#[test]
fn sensitive_clipboard_offers_never_enter_history() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let (inserted, receiver) = mpsc::channel();
    let store = Arc::new(RecordingHistoryStore {
        inserted,
        next_id: AtomicU64::new(1),
    });
    service
        .configure_history(enabled_history_policy(), store)
        .unwrap();

    let sensitive_offer = ClipboardWriteOffer::new_classified(
        vec![ClipboardMimeType::new("text/plain;charset=utf-8").unwrap()],
        aurea_desktop_api::clipboard::ClipboardContentClassification::Sensitive,
    )
    .unwrap();
    service
        .write(
            sensitive_offer,
            Arc::new(BytesSource(b"do not retain".to_vec())),
        )
        .unwrap();

    assert!(matches!(
        receiver.recv_timeout(Duration::from_millis(150)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));
}

#[test]
fn durable_history_preference_rejects_a_session_only_store() {
    let service = ClipboardService::new();
    let (inserted, _receiver) = mpsc::channel();
    let store = Arc::new(RecordingHistoryStore {
        inserted,
        next_id: AtomicU64::new(1),
    });
    let policy = ClipboardHistoryPolicy {
        persist_across_restarts: true,
        ..enabled_history_policy()
    };

    assert_eq!(
        service.configure_history(policy, store),
        Err(ClipboardError::ProviderUnavailable)
    );
}

#[test]
fn explicit_session_store_starts_with_an_empty_history() {
    let service = ClipboardService::new();
    service
        .configure_history(
            ClipboardHistoryPolicy::default(),
            Arc::new(VolatileClipboardHistoryStore::new()),
        )
        .unwrap();

    let entries = service
        .history(aurea_desktop_api::clipboard::ClipboardHistoryQuery {
            before: None,
            limit: 20,
        })
        .unwrap();
    assert!(entries.is_empty());

    // A session-only store must reject a later request for durable retention.
    let durable_policy = ClipboardHistoryPolicy {
        enabled: true,
        persist_across_restarts: true,
        ..ClipboardHistoryPolicy::default()
    };
    assert_eq!(
        service.set_history_policy(durable_policy),
        Err(ClipboardError::ProviderUnavailable)
    );
}

#[test]
fn image_and_gif_payloads_survive_live_copy_and_paste_byte_for_byte() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);

    for (mime_name, payload) in [
        (
            "image/png",
            b"\\x89PNG\r\n\\x1a\\nAureaOS-image".as_slice(),
        ),
        ("image/gif", b"GIF89aAureaOS-animation".as_slice()),
    ] {
        let mime = ClipboardMimeType::new(mime_name).unwrap();
        let id = service
            .write(
                classified_offer(
                    mime_name,
                    aurea_desktop_api::clipboard::ClipboardContentClassification::General,
                ),
                Arc::new(BytesSource(payload.to_vec())),
            )
            .unwrap();

        let stream = service.read(id, &mime).unwrap();
        let mut pasted = Vec::new();
        loop {
            match stream.recv_timeout(Duration::from_secs(1)).unwrap() {
                ClipboardTransferEvent::Chunk(chunk) => pasted.extend_from_slice(&chunk),
                ClipboardTransferEvent::Finished => break,
                ClipboardTransferEvent::Failed(error) => panic!("paste failed: {error:?}"),
            }
        }
        assert_eq!(pasted, payload, "payload changed for {mime_name}");
    }
}


#[test]
fn history_prefers_text_and_retains_common_static_raster_representations() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let (inserted, receiver) = mpsc::channel();
    let store = Arc::new(RecordingHistoryStore {
        inserted,
        next_id: AtomicU64::new(1),
    });
    service.configure_history(enabled_history_policy(), store).unwrap();

    let mimes = [
        "text/plain;charset=utf-8",
        "text/plain",
        "UTF8_STRING",
        "image/png",
        "image/jpeg",
        "image/webp",
    ].into_iter().map(|name| ClipboardMimeType::new(name).unwrap()).collect();
    let offer = ClipboardWriteOffer::new_classified(
        mimes,
        aurea_desktop_api::clipboard::ClipboardContentClassification::General,
    ).unwrap();
    service.write(offer, Arc::new(BytesSource(b"multi-format payload".to_vec()))).unwrap();

    let entry = receiver.recv_timeout(Duration::from_secs(2)).unwrap();
    let retained = entry.representations.iter()
        .map(|representation| representation.mime_type.as_str())
        .collect::<Vec<_>>();
    assert_eq!(retained, vec![
        "text/plain;charset=utf-8", "image/png", "image/jpeg", "image/webp"
    ]);
    assert_eq!(entry.text_preview.as_deref(), Some("multi-format payload"));
}

#[test]
fn history_retains_allowed_png_but_excludes_gif_and_sensitive_image_data() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let (inserted, receiver) = mpsc::channel();
    let store = Arc::new(RecordingHistoryStore {
        inserted,
        next_id: AtomicU64::new(1),
    });
    service
        .configure_history(enabled_history_policy(), store)
        .unwrap();

    let png = b"\\x89PNG\r\n\\x1a\\nimage-payload".to_vec();
    service
        .write(
            classified_offer(
                "image/png",
                aurea_desktop_api::clipboard::ClipboardContentClassification::General,
            ),
            Arc::new(BytesSource(png.clone())),
        )
        .unwrap();

    let entry = receiver.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(entry.representations.len(), 1);
    assert_eq!(entry.representations[0].mime_type.as_str(), "image/png");
    assert_eq!(entry.representations[0].payload, png);
    assert!(
        entry.text_preview.is_none(),
        "binary image data must not produce a text preview"
    );

    service
        .write(
            classified_offer(
                "image/gif",
                aurea_desktop_api::clipboard::ClipboardContentClassification::General,
            ),
            Arc::new(BytesSource(b"GIF89a-sensitive-animation".to_vec())),
        )
        .unwrap();
    service
        .write(
            classified_offer(
                "image/png",
                aurea_desktop_api::clipboard::ClipboardContentClassification::Sensitive,
            ),
            Arc::new(BytesSource(b"\\x89PNG\r\n\\x1a\\nsecret-image".to_vec())),
        )
        .unwrap();

    assert!(matches!(
        receiver.recv_timeout(Duration::from_millis(200)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));
}

#[test]
fn live_copy_and_paste_survive_history_snapshot_panic() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let offer_id = service
        .write(offer(), Arc::new(PanickingHistorySnapshotSource))
        .expect("history snapshot panic must not reject live copy");

    let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
    let stream = service.read(offer_id, &mime).unwrap();
    assert_eq!(
        stream.recv_timeout(Duration::from_secs(1)).unwrap(),
        ClipboardTransferEvent::Chunk(b"still live".to_vec())
    );
    assert_eq!(
        stream.recv_timeout(Duration::from_secs(1)).unwrap(),
        ClipboardTransferEvent::Finished
    );
}

#[test]
fn live_copy_and_paste_survive_history_storage_failure() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);

    // The receiver is intentionally dropped: the asynchronous history store
    // will fail its insert, but this must not affect the live selection.
    let (inserted, receiver) = mpsc::channel();
    drop(receiver);
    let store = Arc::new(RecordingHistoryStore {
        inserted,
        next_id: AtomicU64::new(1),
    });
    service
        .configure_history(enabled_history_policy(), store)
        .unwrap();

    let payload = b"live clipboard remains available";
    let offer_id = service
        .write(offer(), Arc::new(BytesSource(payload.to_vec())))
        .expect("history failure must not reject a successful live copy");

    let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
    let stream = service
        .read(offer_id, &mime)
        .expect("current selection must remain readable after history failure");
    let mut pasted = Vec::new();
    loop {
        match stream.recv_timeout(Duration::from_secs(2)).unwrap() {
            ClipboardTransferEvent::Chunk(chunk) => pasted.extend_from_slice(&chunk),
            ClipboardTransferEvent::Finished => break,
            ClipboardTransferEvent::Failed(error) => panic!("live paste failed: {error:?}"),
        }
    }
    assert_eq!(pasted, payload);
    assert_eq!(service.snapshot().offer.unwrap().id(), offer_id);
}

#[test]
fn oversized_history_candidate_is_dropped_without_truncating_or_storing() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let (inserted, receiver) = mpsc::channel();
    let store = Arc::new(RecordingHistoryStore {
        inserted,
        next_id: AtomicU64::new(1),
    });
    let policy = ClipboardHistoryPolicy {
        maximum_entry_bytes: 8,
        ..enabled_history_policy()
    };
    service.configure_history(policy, store).unwrap();

    service
        .write(
            offer(),
            Arc::new(BytesSource(b"payload-is-too-large".to_vec())),
        )
        .unwrap();

    assert!(matches!(
        receiver.recv_timeout(Duration::from_millis(250)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));
}

#[test]
fn restoring_history_republishes_payload_without_creating_a_duplicate_entry() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    service
        .configure_history(
            enabled_history_policy(),
            Arc::new(VolatileClipboardHistoryStore::new()),
        )
        .unwrap();

    let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
    let payload = b"restore this clipboard item";
    service
        .write(offer(), Arc::new(BytesSource(payload.to_vec())))
        .unwrap();

    let entry = (0..100)
        .find_map(|_| {
            let entries = service
                .history(ClipboardHistoryQuery { before: None, limit: 10 })
                .unwrap();
            if entries.is_empty() {
                std::thread::sleep(Duration::from_millis(10));
                None
            } else {
                Some(entries[0].clone())
            }
        })
        .expect("history capture should finish");

    let restored_offer = service
        .restore_history(entry.id, &mime)
        .expect("history entry should become the active selection");
    let snapshot = service.snapshot();
    assert_eq!(snapshot.offer.unwrap().id(), restored_offer);

    let stream = service.read(restored_offer, &mime).unwrap();
    let mut restored = Vec::new();
    loop {
        match stream.recv_timeout(Duration::from_secs(1)).unwrap() {
            ClipboardTransferEvent::Chunk(chunk) => restored.extend_from_slice(&chunk),
            ClipboardTransferEvent::Finished => break,
            ClipboardTransferEvent::Failed(error) => panic!("restore read failed: {error:?}"),
        }
    }
    assert_eq!(restored, payload);

    std::thread::sleep(Duration::from_millis(100));
    let entries = service
        .history(ClipboardHistoryQuery { before: None, limit: 10 })
        .unwrap();
    assert_eq!(entries.len(), 1, "restoring must not duplicate history");
    assert_eq!(entries[0].id, entry.id);
}

#[test]
fn restoring_binary_history_preserves_the_original_mime_representation() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    service
        .configure_history(
            enabled_history_policy(),
            Arc::new(VolatileClipboardHistoryStore::new()),
        )
        .unwrap();

    let mime = ClipboardMimeType::new("image/png").unwrap();
    let payload = b"\x89PNG\r\n\x1a\nAureaOS-restored-image";
    let offer = ClipboardWriteOffer::new_classified(
        vec![mime.clone()],
        aurea_desktop_api::clipboard::ClipboardContentClassification::General,
    )
    .unwrap();
    service
        .write(offer, Arc::new(BytesSource(payload.to_vec())))
        .unwrap();

    let entry = (0..100)
        .find_map(|_| {
            let entries = service
                .history(ClipboardHistoryQuery { before: None, limit: 10 })
                .unwrap();
            if entries.is_empty() {
                std::thread::sleep(Duration::from_millis(10));
                None
            } else {
                Some(entries[0].clone())
            }
        })
        .expect("image history capture should finish");

    let restored_offer = service.restore_history(entry.id, &mime).unwrap();
    let stream = service.read(restored_offer, &mime).unwrap();
    let mut restored = Vec::new();
    loop {
        match stream.recv_timeout(Duration::from_secs(1)).unwrap() {
            ClipboardTransferEvent::Chunk(chunk) => restored.extend_from_slice(&chunk),
            ClipboardTransferEvent::Finished => break,
            ClipboardTransferEvent::Failed(error) => panic!("image restore failed: {error:?}"),
        }
    }
    assert_eq!(restored, payload);
}


#[test]
fn restoring_jpeg_and_webp_history_preserves_mime_and_payload() {
    for (mime_name, payload) in [
        ("image/jpeg", b"jpeg-binary-payload".as_slice()),
        ("image/webp", b"webp-binary-payload".as_slice()),
    ] {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        service.configure_history(
            enabled_history_policy(),
            Arc::new(VolatileClipboardHistoryStore::new()),
        ).unwrap();

        let mime = ClipboardMimeType::new(mime_name).unwrap();
        let offer = ClipboardWriteOffer::new_classified(
            vec![mime.clone()],
            aurea_desktop_api::clipboard::ClipboardContentClassification::General,
        ).unwrap();
        service.write(offer, Arc::new(BytesSource(payload.to_vec()))).unwrap();

        let entry = (0..100).find_map(|_| {
            let entries = service.history(ClipboardHistoryQuery { before: None, limit: 10 }).unwrap();
            if entries.is_empty() {
                std::thread::sleep(Duration::from_millis(10));
                None
            } else {
                Some(entries[0].clone())
            }
        }).expect("raster history capture should complete");
        assert!(entry.mime_types.contains(&mime));

        let restored_offer = service.restore_history(entry.id, &mime).unwrap();
        let stream = service.read(restored_offer, &mime).unwrap();
        let mut restored = Vec::new();
        loop {
            match stream.recv_timeout(Duration::from_secs(1)).unwrap() {
                ClipboardTransferEvent::Chunk(chunk) => restored.extend_from_slice(&chunk),
                ClipboardTransferEvent::Finished => break,
                ClipboardTransferEvent::Failed(error) => panic!("raster restore failed: {error:?}"),
            }
        }
        assert_eq!(restored, payload, "restored bytes changed for {mime_name}");
    }
}


#[test]
fn file_list_history_preserves_uri_list_and_file_manager_operation_payloads() {
    for (mime_name, payload) in [
        ("text/uri-list", b"file:///home/user/Pictures/photo.jpg\r\n".as_slice()),
        ("x-special/gnome-copied-files", b"copy\nfile:///home/user/Documents/report.pdf\n".as_slice()),
    ] {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        service.configure_history(
            enabled_history_policy(),
            Arc::new(VolatileClipboardHistoryStore::new()),
        ).unwrap();

        let mime = ClipboardMimeType::new(mime_name).unwrap();
        let offer = ClipboardWriteOffer::new_classified(
            vec![mime.clone()],
            aurea_desktop_api::clipboard::ClipboardContentClassification::General,
        ).unwrap();
        service.write(offer, Arc::new(BytesSource(payload.to_vec()))).unwrap();

        let entry = (0..100).find_map(|_| {
            let entries = service.history(ClipboardHistoryQuery { before: None, limit: 10 }).unwrap();
            if entries.is_empty() {
                std::thread::sleep(Duration::from_millis(10));
                None
            } else {
                Some(entries[0].clone())
            }
        }).expect("file-list history capture should complete");
        assert!(entry.mime_types.contains(&mime));

        let restored_offer = service.restore_history(entry.id, &mime).unwrap();
        let stream = service.read(restored_offer, &mime).unwrap();
        let mut restored = Vec::new();
        loop {
            match stream.recv_timeout(Duration::from_secs(1)).unwrap() {
                ClipboardTransferEvent::Chunk(chunk) => restored.extend_from_slice(&chunk),
                ClipboardTransferEvent::Finished => break,
                ClipboardTransferEvent::Failed(error) => panic!("file-list restore failed: {error:?}"),
            }
        }
        assert_eq!(restored, payload, "file-list payload changed for {mime_name}");
    }
}

#[test]
fn authenticated_client_copy_survives_history_snapshot_panic() {
    let service = ClipboardService::new();
    let client = service.register_client().unwrap();

    let offer_id = service
        .write_for(client, offer(), Arc::new(PanickingHistorySnapshotSource))
        .expect("history snapshot panic must not reject an authenticated client write");

    assert_eq!(service.snapshot().offer.unwrap().id(), offer_id);
    assert_eq!(service.owned_offer(client).unwrap().unwrap().id(), offer_id);

    let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
    let stream = service.read_for(client, offer_id, &mime).unwrap();
    assert_eq!(
        stream.recv_timeout(Duration::from_secs(1)).unwrap(),
        ClipboardTransferEvent::Chunk(b"still live".to_vec())
    );
    assert_eq!(
        stream.recv_timeout(Duration::from_secs(1)).unwrap(),
        ClipboardTransferEvent::Finished
    );
}

struct MutableSelectionSource(Arc<std::sync::Mutex<Vec<u8>>>);

impl ClipboardWriteSource for MutableSelectionSource {
    fn stream(
        &self,
        _mime_type: &ClipboardMimeType,
        sink: ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        let snapshot = self.0.lock().unwrap().clone();
        sink.send_chunk(snapshot)
    }

    fn history_snapshot(&self) -> Option<Arc<dyn ClipboardWriteSource>> {
        let snapshot = self.0.lock().unwrap().clone();
        Some(Arc::new(BytesSource(snapshot)))
    }
}

#[test]
fn trusted_write_history_uses_the_snapshot_taken_before_selection_replacement() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let (inserted, receiver) = mpsc::channel();
    let store = Arc::new(RecordingHistoryStore {
        inserted,
        next_id: AtomicU64::new(1),
    });
    service.configure_history(enabled_history_policy(), store).unwrap();

    let live_bytes = Arc::new(std::sync::Mutex::new(b"original selection".to_vec()));
    service
        .write(offer(), Arc::new(MutableSelectionSource(Arc::clone(&live_bytes))))
        .expect("live selection publication succeeds");

    // Replacing the live source must not mutate the history lease already
    // captured synchronously by the provider.
    *live_bytes.lock().unwrap() = b"replacement selection".to_vec();

    let entry = receiver.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(
        entry.representations[0].payload,
        b"original selection",
        "history must retain the immutable snapshot, not reread the live source"
    );
}
