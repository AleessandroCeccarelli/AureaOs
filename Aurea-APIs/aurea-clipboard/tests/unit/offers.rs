// SPDX-License-Identifier: GPL-3.0-or-later
// Focused Clipboard service tests: offers.
use super::*;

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

struct ChunkBeforeReplacementSource {
    chunk_sent: std::sync::mpsc::Sender<()>,
}

impl ClipboardWriteSource for ChunkBeforeReplacementSource {
    fn stream(
        &self,
        _mime_type: &ClipboardMimeType,
        sink: ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        sink.send_chunk(b"queued-before-replacement".to_vec())?;
        let _ = self.chunk_sent.send(());
        while !sink.is_cancelled() {
            std::thread::sleep(Duration::from_millis(1));
        }
        Err(ClipboardError::TransferClosed)
    }
}

#[test]
fn replacing_an_offer_discards_queued_chunks_from_the_previous_generation() {
    let service = ClipboardService::new();
    service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
    let (chunk_sent, chunk_ready) = std::sync::mpsc::channel();
    let first = service
        .write(
            offer(),
            Arc::new(ChunkBeforeReplacementSource { chunk_sent }),
        )
        .unwrap();
    let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
    let stream = service.read(first, &mime).unwrap();

    chunk_ready.recv_timeout(Duration::from_secs(1)).unwrap();
    let second = service
        .write(offer(), Arc::new(BytesSource(b"new-offer".to_vec())))
        .unwrap();

    assert_ne!(first, second);
    assert_eq!(
        stream.recv_timeout(Duration::from_secs(1)).unwrap(),
        ClipboardTransferEvent::Failed(ClipboardError::OfferChanged)
    );
    assert_eq!(service.snapshot().offer.unwrap().id(), second);
    assert!(matches!(
        stream.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Empty)
            | Err(std::sync::mpsc::TryRecvError::Disconnected)
    ));
}

