// SPDX-License-Identifier: GPL-3.0-or-later
// Clipboard service tests migrated from src/tests.rs.
use super::*;
use aurea_desktop_api::clipboard::{
    ClipboardTransferEvent, ClipboardTransferSender, MAX_CLIPBOARD_CHUNK_BYTES,
};
use std::{sync::atomic::AtomicUsize, time::Duration};

#[derive(Clone)]
struct BytesSource(Vec<u8>);

impl ClipboardWriteSource for BytesSource {
    fn history_snapshot(&self) -> Option<Arc<dyn ClipboardWriteSource>> {
        Some(Arc::new(self.clone()))
    }

    fn stream(
        &self,
        _mime_type: &ClipboardMimeType,
        sink: ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        for chunk in self.0.chunks(MAX_CLIPBOARD_CHUNK_BYTES) {
            sink.send_chunk(chunk.to_vec())?;
        }
        Ok(())
    }
}

fn offer() -> ClipboardWriteOffer {
    ClipboardWriteOffer::new_classified(
        vec![ClipboardMimeType::new("text/plain;charset=utf-8").unwrap()],
        aurea_desktop_api::clipboard::ClipboardContentClassification::General,
    )
    .unwrap()
}

#[test]
fn shell_subscribers_receive_client_lifecycle_and_permission_events() {
    let service = ClipboardService::new();
    let events = service.subscribe_client_events();
    let client = service.register_client().unwrap();

    assert_eq!(
        events.recv_timeout(Duration::from_secs(1)).unwrap(),
        ClipboardClientEvent::Connected { client }
    );

    service
        .set_client_permissions(
            client,
            ClipboardPermission::Denied,
            ClipboardPermission::Granted,
        )
        .unwrap();
    assert_eq!(
        events.recv_timeout(Duration::from_secs(1)).unwrap(),
        ClipboardClientEvent::PermissionsChanged {
            client,
            read: ClipboardPermission::Denied,
            write: ClipboardPermission::Granted,
        }
    );

    service.unregister_client(client);
    assert_eq!(
        events.recv_timeout(Duration::from_secs(1)).unwrap(),
        ClipboardClientEvent::Disconnected { client }
    );
}

#[test]
fn clipboard_clients_receive_isolated_default_permissions() {
    let service = ClipboardService::new();
    let writer = service.register_client().unwrap();
    let reader = service.register_client().unwrap();

    assert!(service.client_can_read(writer));
    assert!(service.client_can_read(reader));

    let offer_id = service
        .write_for(writer, offer(), Arc::new(BytesSource(b"private".to_vec())))
        .unwrap();

    assert_eq!(
        service.set_client_permissions(
            reader,
            ClipboardPermission::Denied,
            ClipboardPermission::Granted,
        ),
        Ok(true)
    );
    assert!(!service.client_can_read(reader));
    assert!(service.client_can_read(writer));
    assert_eq!(
        service.client_permissions(reader),
        Ok((ClipboardPermission::Denied, ClipboardPermission::Granted))
    );
    assert_eq!(
        service.set_client_permissions(
            reader,
            ClipboardPermission::Granted,
            ClipboardPermission::Granted,
        ),
        Ok(true)
    );
    assert!(service.client_can_read(reader));

    service.unregister_client(writer);
    assert!(service.snapshot().offer.is_none());
    assert!(service.client_can_read(reader));
    assert!(matches!(
        service.set_client_permissions(
            writer,
            ClipboardPermission::Granted,
            ClipboardPermission::Granted,
        ),
        Err(ClipboardError::PermissionDenied)
    ));
    assert_ne!(offer_id.value(), 0);
}

#[test]
fn revoking_a_client_write_grant_removes_only_its_offer() {
    let service = ClipboardService::new();
    let writer = service.register_client().unwrap();
    let other = service.register_client().unwrap();

    service
        .write_for(writer, offer(), Arc::new(BytesSource(vec![1])))
        .unwrap();
    assert_eq!(
        service.set_client_permissions(
            writer,
            ClipboardPermission::PromptRequired,
            ClipboardPermission::Denied,
        ),
        Ok(true)
    );
    assert!(service.snapshot().offer.is_none());

    assert_eq!(
        service.set_client_permissions(
            other,
            ClipboardPermission::Denied,
            ClipboardPermission::Granted,
        ),
        Ok(true)
    );
    assert!(!service.client_can_read(other));
    assert_eq!(
        service.set_client_permissions(
            other,
            ClipboardPermission::Granted,
            ClipboardPermission::Granted,
        ),
        Ok(true)
    );
    assert!(service.client_can_read(other));
    assert!(
        service
            .write_for(other, offer(), Arc::new(BytesSource(vec![2])))
            .is_ok()
    );
}

#[test]
fn per_client_read_revocation_cancels_only_that_clients_active_transfer() {
    let service = ClipboardService::new();
    let writer = service.register_client().unwrap();
    let reader = service.register_client().unwrap();
    let id = service
        .write_for(writer, offer(), Arc::new(CancellationAwareSource))
        .unwrap();
    let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
    let stream = service.read_for(reader, id, &mime).unwrap();

    service
        .set_client_permissions(
            reader,
            ClipboardPermission::Denied,
            ClipboardPermission::Granted,
        )
        .unwrap();

    assert_eq!(
        stream.recv_timeout(Duration::from_secs(1)).unwrap(),
        ClipboardTransferEvent::Failed(ClipboardError::PermissionDenied)
    );
    assert!(service.client_can_read(writer));
    assert!(!service.client_can_read(reader));
    assert_eq!(service.snapshot().offer.unwrap().id(), id);
}

#[test]
fn writes_offer_and_reads_its_payload_asynchronously() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let id = service
        .write(
            offer(),
            Arc::new(BytesSource("AureaOS".as_bytes().to_vec())),
        )
        .unwrap();
    let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
    let stream = service.read(id, &mime).unwrap();
    assert_eq!(
        stream.recv_timeout(Duration::from_secs(1)).unwrap(),
        ClipboardTransferEvent::Chunk(b"AureaOS".to_vec())
    );
    assert_eq!(
        stream.recv_timeout(Duration::from_secs(1)).unwrap(),
        ClipboardTransferEvent::Finished
    );
}

#[test]
fn large_payload_is_streamed_in_bounded_chunks_without_truncation() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let payload = vec![0x5a; MAX_CLIPBOARD_CHUNK_BYTES * 20 + 17];
    let expected_len = payload.len();
    let id = service
        .write(offer(), Arc::new(BytesSource(payload)))
        .unwrap();
    let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
    let stream = service.read(id, &mime).unwrap();

    let mut received = 0;
    loop {
        match stream.recv_timeout(Duration::from_secs(2)).unwrap() {
            ClipboardTransferEvent::Chunk(chunk) => {
                assert!(!chunk.is_empty());
                assert!(chunk.len() <= MAX_CLIPBOARD_CHUNK_BYTES);
                received += chunk.len();
            }
            ClipboardTransferEvent::Finished => break,
            ClipboardTransferEvent::Failed(error) => panic!("transfer failed: {error:?}"),
        }
    }
    assert_eq!(received, expected_len);
}

struct FailingSource;

impl ClipboardWriteSource for FailingSource {
    fn stream(
        &self,
        _mime_type: &ClipboardMimeType,
        _sink: ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        Err(ClipboardError::TransportFailure)
    }
}

struct PanickingSource;

impl ClipboardWriteSource for PanickingSource {
    fn stream(
        &self,
        _mime_type: &ClipboardMimeType,
        _sink: ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        panic!("clipboard source panic fixture");
    }
}

#[test]
fn source_panics_are_contained_as_transfer_failures() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let id = service.write(offer(), Arc::new(PanickingSource)).unwrap();
    let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
    let stream = service.read(id, &mime).unwrap();

    assert_eq!(
        stream.recv_timeout(Duration::from_secs(1)).unwrap(),
        ClipboardTransferEvent::Failed(ClipboardError::TransportFailure)
    );
}

#[test]
fn source_failure_is_delivered_as_a_terminal_transfer_event() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let id = service.write(offer(), Arc::new(FailingSource)).unwrap();
    let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
    let stream = service.read(id, &mime).unwrap();

    assert_eq!(
        stream.recv_timeout(Duration::from_secs(1)).unwrap(),
        ClipboardTransferEvent::Failed(ClipboardError::TransportFailure)
    );
}

#[test]
fn stale_offer_and_unsupported_mime_are_rejected() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let id = service
        .write(offer(), Arc::new(BytesSource(vec![1])))
        .unwrap();
    let mime = ClipboardMimeType::new("text/plain").unwrap();
    assert!(matches!(
        service.read(ClipboardOfferId::from_provider(id.value() + 1), &mime),
        Err(ClipboardError::OfferChanged)
    ));
    assert!(matches!(
        service.read(id, &mime),
        Err(ClipboardError::UnsupportedMimeType)
    ));
}

#[test]
fn read_permission_is_enforced_and_revocation_takes_effect() {
    let service = ClipboardService::new();
    let id = service
        .write(offer(), Arc::new(BytesSource(vec![1])))
        .unwrap();
    let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
    assert!(matches!(
        service.read(id, &mime),
        Err(ClipboardError::PermissionRequired)
    ));
    service.set_permissions(ClipboardPermission::Denied, ClipboardPermission::Granted);
    assert!(matches!(
        service.read(id, &mime),
        Err(ClipboardError::PermissionDenied)
    ));
}

struct CancellationAwareSource;

impl ClipboardWriteSource for CancellationAwareSource {
    fn stream(
        &self,
        _mime_type: &ClipboardMimeType,
        sink: ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        while !sink.is_cancelled() {
            std::thread::sleep(Duration::from_millis(2));
        }
        Err(ClipboardError::TransferClosed)
    }
}

#[test]
fn read_permission_revocation_cancels_in_flight_transfer_without_erasing_offer() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let id = service
        .write(offer(), Arc::new(CancellationAwareSource))
        .unwrap();
    let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
    let stream = service.read(id, &mime).unwrap();

    service.set_permissions(ClipboardPermission::Denied, ClipboardPermission::Granted);

    assert_eq!(
        stream.recv_timeout(Duration::from_secs(1)).unwrap(),
        ClipboardTransferEvent::Failed(ClipboardError::PermissionDenied)
    );
    assert_eq!(service.snapshot().offer.unwrap().id(), id);
}

#[test]
fn replacing_an_offer_cancels_reads_of_the_previous_generation() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let id = service
        .write(offer(), Arc::new(CancellationAwareSource))
        .unwrap();
    let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
    let stream = service.read(id, &mime).unwrap();

    service
        .write(offer(), Arc::new(CancellationAwareSource))
        .unwrap();

    assert_eq!(
        stream.recv_timeout(Duration::from_secs(1)).unwrap(),
        ClipboardTransferEvent::Failed(ClipboardError::OfferChanged)
    );
}

struct InvalidSource(Arc<AtomicUsize>);

impl ClipboardWriteSource for InvalidSource {
    fn stream(
        &self,
        _mime_type: &ClipboardMimeType,
        _sink: ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        Err(ClipboardError::ProviderUnavailable)
    }

    fn cancel(&self) {
        self.0.fetch_add(1, Ordering::AcqRel);
    }

    fn is_valid(&self) -> bool {
        false
    }
}

#[test]
fn dead_wayland_sources_are_pruned_from_the_authoritative_snapshot() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let cancellations = Arc::new(AtomicUsize::new(0));
    service
        .write(offer(), Arc::new(InvalidSource(Arc::clone(&cancellations))))
        .unwrap();

    assert!(service.snapshot().offer.is_none());
    assert_eq!(cancellations.load(Ordering::Acquire), 1);
}

struct CancelTrackingSource(Arc<AtomicUsize>);

impl ClipboardWriteSource for CancelTrackingSource {
    fn stream(
        &self,
        _mime_type: &ClipboardMimeType,
        _sink: ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        Ok(())
    }

    fn cancel(&self) {
        self.0.fetch_add(1, Ordering::AcqRel);
    }
}

#[test]
fn revoking_write_permission_clears_the_owned_source() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let cancellations = Arc::new(AtomicUsize::new(0));
    service
        .write(
            offer(),
            Arc::new(CancelTrackingSource(Arc::clone(&cancellations))),
        )
        .unwrap();

    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Denied);

    assert!(service.snapshot().offer.is_none());
    assert_eq!(cancellations.load(Ordering::Acquire), 1);
}

#[test]
fn replaced_and_cleared_sources_are_cancelled_once() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let first_cancellations = Arc::new(AtomicUsize::new(0));
    let second_cancellations = Arc::new(AtomicUsize::new(0));

    service
        .write(
            offer(),
            Arc::new(CancelTrackingSource(Arc::clone(&first_cancellations))),
        )
        .unwrap();
    service
        .write(
            offer(),
            Arc::new(CancelTrackingSource(Arc::clone(&second_cancellations))),
        )
        .unwrap();

    assert_eq!(first_cancellations.load(Ordering::Acquire), 1);
    assert_eq!(second_cancellations.load(Ordering::Acquire), 0);

    service.clear().unwrap();
    assert_eq!(second_cancellations.load(Ordering::Acquire), 1);
}

#[test]
fn replacing_and_clearing_offer_updates_the_single_authoritative_snapshot() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let first = service
        .write(offer(), Arc::new(BytesSource(vec![1])))
        .unwrap();
    let second = service
        .write(offer(), Arc::new(BytesSource(vec![2])))
        .unwrap();
    assert_ne!(first, second);
    assert_eq!(service.snapshot().offer.unwrap().id(), second);
    service.clear().unwrap();
    assert!(service.snapshot().offer.is_none());
}

struct RecordingHistoryStore {
    inserted: mpsc::Sender<NewHistoryEntry>,
    next_id: AtomicU64,
}

impl ClipboardHistoryStore for RecordingHistoryStore {
    fn persistence_mode(&self) -> HistoryPersistenceMode {
        HistoryPersistenceMode::SessionOnly
    }

    fn recover(&self) -> Result<HistoryRecovery, ClipboardError> {
        Ok(HistoryRecovery::default())
    }

    fn insert(&self, entry: NewHistoryEntry) -> Result<ClipboardHistoryEntryId, ClipboardError> {
        self.inserted
            .send(entry)
            .map_err(|_| ClipboardError::TransportFailure)?;
        Ok(ClipboardHistoryEntryId::from_service(
            self.next_id.fetch_add(1, Ordering::AcqRel),
        ))
    }

    fn list(
        &self,
        _query: aurea_desktop_api::clipboard::ClipboardHistoryQuery,
    ) -> Result<Vec<aurea_desktop_api::clipboard::ClipboardHistoryEntry>, ClipboardError> {
        Ok(Vec::new())
    }

    fn read(
        &self,
        _entry: ClipboardHistoryEntryId,
        _mime_type: &ClipboardMimeType,
        _maximum_bytes: u64,
    ) -> Result<Vec<u8>, ClipboardError> {
        Err(ClipboardError::ProviderUnavailable)
    }

    fn delete_expired(&self, _cutoff_unix_millis: u64) -> Result<u64, ClipboardError> {
        Ok(0)
    }

    fn enforce_entry_limit(&self, _maximum_entries: u16) -> Result<u64, ClipboardError> {
        Ok(0)
    }

    fn clear(&self) -> Result<(), ClipboardError> {
        Ok(())
    }
}

fn enabled_history_policy() -> ClipboardHistoryPolicy {
    ClipboardHistoryPolicy {
        enabled: true,
        persist_across_restarts: false,
        maximum_entries: 20,
        maximum_entry_bytes: 1024,
        retention_seconds: 3600,
    }
}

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

fn classified_offer(
    mime: &str,
    classification: aurea_desktop_api::clipboard::ClipboardContentClassification,
) -> ClipboardWriteOffer {
    ClipboardWriteOffer::new_classified(vec![ClipboardMimeType::new(mime).unwrap()], classification)
        .unwrap()
}

#[test]
fn image_and_gif_payloads_survive_live_copy_and_paste_byte_for_byte() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);

    for (mime_name, payload) in [
        (
            "image/png",
            b"\\x89PNG\\r\\n\\x1a\\nAureaOS-image".as_slice(),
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

    let png = b"\\x89PNG\\r\\n\\x1a\\nimage-payload".to_vec();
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
            Arc::new(BytesSource(b"\\x89PNG\\r\\n\\x1a\\nsecret-image".to_vec())),
        )
        .unwrap();

    assert!(matches!(
        receiver.recv_timeout(Duration::from_millis(200)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));
}

struct PartialThenFailSource;

impl ClipboardWriteSource for PartialThenFailSource {
    fn stream(
        &self,
        _mime_type: &ClipboardMimeType,
        sink: ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        sink.send_chunk(b"partial-payload".to_vec())?;
        Err(ClipboardError::TransportFailure)
    }
}

#[test]
fn incomplete_paste_is_reported_as_failure_not_success() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let id = service
        .write(offer(), Arc::new(PartialThenFailSource))
        .unwrap();
    let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
    let stream = service.read(id, &mime).unwrap();

    assert_eq!(
        stream.recv_timeout(Duration::from_secs(1)).unwrap(),
        ClipboardTransferEvent::Chunk(b"partial-payload".to_vec())
    );
    assert_eq!(
        stream.recv_timeout(Duration::from_secs(1)).unwrap(),
        ClipboardTransferEvent::Failed(ClipboardError::TransportFailure)
    );
}

#[test]
fn malformed_mime_identifiers_are_rejected_before_publication() {
    for invalid in [
        "",
        "text/",
        "/plain",
        "text/plain;broken",
        "text/plain;=utf-8",
        "text/plain\\nforged",
        "image/png/extra",
    ] {
        assert!(
            ClipboardMimeType::new(invalid).is_err(),
            "accepted malformed MIME identifier: {invalid:?}"
        );
    }

    assert!(ClipboardMimeType::new("text/plain;charset=utf-8").is_ok());
    assert!(ClipboardMimeType::new("image/png").is_ok());
    assert!(ClipboardMimeType::new("image/gif").is_ok());
}

struct PanickingHistorySnapshotSource;

impl ClipboardWriteSource for PanickingHistorySnapshotSource {
    fn history_snapshot(&self) -> Option<Arc<dyn ClipboardWriteSource>> {
        panic!("history snapshot failure fixture");
    }

    fn stream(
        &self,
        _mime_type: &ClipboardMimeType,
        sink: ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        sink.send_chunk(b"still live".to_vec())?;
        Ok(())
    }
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
