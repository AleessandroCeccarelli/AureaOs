// SPDX-License-Identifier: GPL-3.0-or-later
// Focused Clipboard service tests: clients.
use super::*;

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
fn disconnecting_a_reader_cancels_only_its_active_transfer() {
    let service = ClipboardService::new();
    let writer = service.register_client().unwrap();
    let disconnected_reader = service.register_client().unwrap();
    let remaining_reader = service.register_client().unwrap();
    let id = service
        .write_for(writer, offer(), Arc::new(CancellationAwareSource))
        .unwrap();
    let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();

    let disconnected_stream = service.read_for(disconnected_reader, id, &mime).unwrap();
    let remaining_stream = service.read_for(remaining_reader, id, &mime).unwrap();

    service.unregister_client(disconnected_reader);

    assert_eq!(
        disconnected_stream
            .recv_timeout(Duration::from_secs(1))
            .unwrap(),
        ClipboardTransferEvent::Failed(ClipboardError::PermissionDenied)
    );
    assert!(service.client_can_read(remaining_reader));
    assert_eq!(service.snapshot().offer.unwrap().id(), id);

    // The remaining reader's transfer is independent of the disconnected peer.
    assert!(matches!(
        remaining_stream.recv_timeout(Duration::from_millis(50)),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout)
    ));
}

struct ChunkBeforeCancellationSource {
    chunk_sent: std::sync::mpsc::Sender<()>,
}

impl ClipboardWriteSource for ChunkBeforeCancellationSource {
    fn stream(
        &self,
        _mime_type: &ClipboardMimeType,
        sink: ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        sink.send_chunk(b"queued-before-revocation".to_vec())?;
        let _ = self.chunk_sent.send(());
        while !sink.is_cancelled() {
            std::thread::sleep(Duration::from_millis(1));
        }
        Err(ClipboardError::TransferClosed)
    }
}

#[test]
fn read_revocation_discards_queued_chunks_before_reporting_terminal_failure() {
    let service = ClipboardService::new();
    let writer = service.register_client().unwrap();
    let reader = service.register_client().unwrap();
    let (chunk_sent, chunk_ready) = std::sync::mpsc::channel();
    let id = service
        .write_for(
            writer,
            offer(),
            Arc::new(ChunkBeforeCancellationSource { chunk_sent }),
        )
        .unwrap();
    let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
    let stream = service.read_for(reader, id, &mime).unwrap();

    chunk_ready.recv_timeout(Duration::from_secs(1)).unwrap();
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
    assert!(matches!(
        stream.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Empty)
            | Err(std::sync::mpsc::TryRecvError::Disconnected)
    ));
}

#[test]
fn disconnecting_an_offer_owner_discards_queued_chunks_and_preserves_other_clients() {
    let service = ClipboardService::new();
    let writer = service.register_client().unwrap();
    let reader = service.register_client().unwrap();
    let unrelated = service.register_client().unwrap();
    let (chunk_sent, chunk_ready) = std::sync::mpsc::channel();
    let id = service
        .write_for(
            writer,
            offer(),
            Arc::new(ChunkBeforeCancellationSource { chunk_sent }),
        )
        .unwrap();
    let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
    let stream = service.read_for(reader, id, &mime).unwrap();

    chunk_ready.recv_timeout(Duration::from_secs(1)).unwrap();
    service.unregister_client(writer);

    assert_eq!(
        stream.recv_timeout(Duration::from_secs(1)).unwrap(),
        ClipboardTransferEvent::Failed(ClipboardError::OfferChanged)
    );
    assert!(service.snapshot().offer.is_none());
    assert!(service.client_can_read(reader));
    assert!(service.client_can_read(unrelated));
    assert_eq!(
        service.client_permissions(unrelated),
        Ok((ClipboardPermission::Granted, ClipboardPermission::Granted))
    );
    assert!(matches!(
        stream.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Empty)
            | Err(std::sync::mpsc::TryRecvError::Disconnected)
    ));
}
