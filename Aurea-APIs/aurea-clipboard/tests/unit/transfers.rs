// SPDX-License-Identifier: GPL-3.0-or-later
// Focused Clipboard service tests: transfers.
use super::*;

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

