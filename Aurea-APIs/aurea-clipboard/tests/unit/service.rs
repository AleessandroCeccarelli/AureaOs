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

fn classified_offer(
    mime: &str,
    classification: aurea_desktop_api::clipboard::ClipboardContentClassification,
) -> ClipboardWriteOffer {
    ClipboardWriteOffer::new_classified(vec![ClipboardMimeType::new(mime).unwrap()], classification)
        .unwrap()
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
#[path = "history.rs"]
mod history;
#[path = "offers.rs"]
mod offers;
#[path = "transfers.rs"]
mod transfers;
