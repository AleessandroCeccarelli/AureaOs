// SPDX-License-Identifier: GPL-3.0-or-later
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

#[path = "clients.rs"]
mod clients;
#[path = "offers.rs"]
mod offers;
#[path = "transfers.rs"]
mod transfers;
