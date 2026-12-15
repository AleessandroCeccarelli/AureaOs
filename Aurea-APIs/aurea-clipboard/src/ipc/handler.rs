// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard IPC operation dispatcher
// Copyright (C) 2026 Alessandro Ceccarelli

//! Concrete, connection-scoped dispatcher for Clipboard control operations.
//!
//! Write payloads are staged in bounded memory and become visible only after
//! FinishWrite. Transfer IDs are bound to the authenticated socket connection.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

use aurea_desktop_api::clipboard::{
    ApplicationClipboard, ClipboardError, ClipboardMimeType, ClipboardTransferSender,
    ClipboardWriteOffer, ClipboardWriteSource, MAX_CLIPBOARD_CHUNK_BYTES,
    MAX_CLIPBOARD_TRANSFER_BYTES,
};

use super::{
    ClipboardIpcHandlerError, ClipboardIpcRequest, ClipboardIpcRequestHandler, ClipboardIpcResponse,
};

const MAX_PENDING_WRITES_PER_CONNECTION: usize = 4;
const MAX_PENDING_WRITES_GLOBAL: usize = 16;
const MAX_PENDING_WRITE_BYTES_PER_CONNECTION: u64 = 32 * 1024 * 1024;
const MAX_PENDING_WRITE_BYTES_GLOBAL: u64 = 64 * 1024 * 1024;

pub struct SystemClipboardIpcHandler {
    next_transfer: AtomicU64,
    writes: Mutex<HashMap<(u64, u64), PendingWrite>>,
}

struct PendingWrite {
    offer: ClipboardWriteOffer,
    representations: HashMap<ClipboardMimeType, Vec<u8>>,
    total_bytes: u64,
}

impl Default for SystemClipboardIpcHandler {
    fn default() -> Self {
        Self {
            // Zero is reserved as an invalid transfer identifier.
            next_transfer: AtomicU64::new(1),
            writes: Mutex::new(HashMap::new()),
        }
    }
}

impl SystemClipboardIpcHandler {
    pub fn new() -> Self {
        Self::default()
    }

    fn begin_write(
        &self,
        connection_id: u64,
        offer: ClipboardWriteOffer,
    ) -> Result<ClipboardIpcResponse, ClipboardIpcHandlerError> {
        let mut writes = self
            .writes
            .lock()
            .map_err(|_| ClipboardIpcHandlerError::Failed)?;
        if writes.len() >= MAX_PENDING_WRITES_GLOBAL
            || writes
                .keys()
                .filter(|(connection, _)| *connection == connection_id)
                .count()
                >= MAX_PENDING_WRITES_PER_CONNECTION
        {
            return Err(ClipboardIpcHandlerError::Unavailable);
        }
        let transfer_id = self
            .next_transfer
            .try_update(Ordering::AcqRel, Ordering::Acquire, |current| {
                current.checked_add(1)
            })
            .map_err(|_| ClipboardIpcHandlerError::Unavailable)?;
        if transfer_id == 0 {
            return Err(ClipboardIpcHandlerError::Unavailable);
        }
        let representations = offer
            .mime_types()
            .iter()
            .cloned()
            .map(|mime| (mime, Vec::new()))
            .collect();
        writes.insert(
            (connection_id, transfer_id),
            PendingWrite {
                offer,
                representations,
                total_bytes: 0,
            },
        );
        Ok(ClipboardIpcResponse::Payload(
            transfer_id.to_be_bytes().to_vec(),
        ))
    }

    fn write_chunk(
        &self,
        connection_id: u64,
        transfer_id: u64,
        mime_type: ClipboardMimeType,
        bytes: Vec<u8>,
    ) -> Result<ClipboardIpcResponse, ClipboardIpcHandlerError> {
        if bytes.is_empty() || bytes.len() > MAX_CLIPBOARD_CHUNK_BYTES {
            return Err(ClipboardIpcHandlerError::Rejected);
        }
        let mut writes = self
            .writes
            .lock()
            .map_err(|_| ClipboardIpcHandlerError::Failed)?;
        let key = (connection_id, transfer_id);
        let pending_total = {
            let pending = writes.get(&key).ok_or(ClipboardIpcHandlerError::Rejected)?;
            if !pending.offer.mime_types().contains(&mime_type) {
                return Err(ClipboardIpcHandlerError::Rejected);
            }
            pending.total_bytes
        };
        let next_total = pending_total
            .checked_add(bytes.len() as u64)
            .ok_or(ClipboardIpcHandlerError::Rejected)?;
        let connection_bytes = writes
            .iter()
            .filter(|((connection, _), _)| *connection == connection_id)
            .map(|(_, pending)| pending.total_bytes)
            .sum::<u64>();
        let global_bytes = writes
            .values()
            .map(|pending| pending.total_bytes)
            .sum::<u64>();
        if next_total > MAX_CLIPBOARD_TRANSFER_BYTES
            || connection_bytes.saturating_add(bytes.len() as u64)
                > MAX_PENDING_WRITE_BYTES_PER_CONNECTION
            || global_bytes.saturating_add(bytes.len() as u64) > MAX_PENDING_WRITE_BYTES_GLOBAL
        {
            return Err(ClipboardIpcHandlerError::Unavailable);
        }
        let pending = writes
            .get_mut(&key)
            .ok_or(ClipboardIpcHandlerError::Rejected)?;
        let representation = pending.representations.entry(mime_type).or_default();
        representation
            .try_reserve(bytes.len())
            .map_err(|_| ClipboardIpcHandlerError::Unavailable)?;
        representation.extend_from_slice(&bytes);
        pending.total_bytes = next_total;
        Ok(ClipboardIpcResponse::Payload(Vec::new()))
    }

    fn finish_write(
        &self,
        connection_id: u64,
        transfer_id: u64,
        clipboard: &dyn ApplicationClipboard,
    ) -> Result<ClipboardIpcResponse, ClipboardIpcHandlerError> {
        let pending = self
            .writes
            .lock()
            .map_err(|_| ClipboardIpcHandlerError::Failed)?
            .remove(&(connection_id, transfer_id))
            .ok_or(ClipboardIpcHandlerError::Rejected)?;
        if pending
            .offer
            .mime_types()
            .iter()
            .any(|mime| !pending.representations.contains_key(mime))
        {
            return Err(ClipboardIpcHandlerError::Rejected);
        }
        let source = Arc::new(BufferedClipboardSource {
            representations: Arc::new(pending.representations),
        });
        let offer_id = clipboard
            .write(pending.offer, source)
            .map_err(map_clipboard_error)?;
        Ok(ClipboardIpcResponse::Payload(
            offer_id.value().to_be_bytes().to_vec(),
        ))
    }

    pub fn disconnect(&self, connection_id: u64) {
        if let Ok(mut writes) = self.writes.lock() {
            writes.retain(|(connection, _), _| *connection != connection_id);
        }
    }

    fn current(
        clipboard: &dyn ApplicationClipboard,
    ) -> Result<ClipboardIpcResponse, ClipboardIpcHandlerError> {
        let offer = clipboard.current().map_err(map_clipboard_error)?;
        let mut output = Vec::new();
        match offer {
            None => output.push(0),
            Some(offer) => {
                output.push(1);
                output.extend_from_slice(&offer.id().value().to_be_bytes());
                output.push(
                    u8::try_from(offer.mime_types().len())
                        .map_err(|_| ClipboardIpcHandlerError::Failed)?,
                );
                for mime in offer.mime_types() {
                    put_string(&mut output, mime.as_str())?;
                }
            }
        }
        Ok(ClipboardIpcResponse::Payload(output))
    }
}

impl ClipboardIpcRequestHandler for SystemClipboardIpcHandler {
    fn handle(
        &self,
        connection_id: u64,
        clipboard: &dyn ApplicationClipboard,
        request: ClipboardIpcRequest,
    ) -> Result<ClipboardIpcResponse, ClipboardIpcHandlerError> {
        match request {
            ClipboardIpcRequest::Current => Self::current(clipboard),
            ClipboardIpcRequest::BeginWrite { offer } => self.begin_write(connection_id, offer),
            ClipboardIpcRequest::WriteChunk {
                transfer_id,
                mime_type,
                bytes,
            } => self.write_chunk(connection_id, transfer_id, mime_type, bytes),
            ClipboardIpcRequest::FinishWrite { transfer_id } => {
                self.finish_write(connection_id, transfer_id, clipboard)
            }
            ClipboardIpcRequest::CancelTransfer { transfer_id } => {
                self.writes
                    .lock()
                    .map_err(|_| ClipboardIpcHandlerError::Failed)?
                    .remove(&(connection_id, transfer_id))
                    .ok_or(ClipboardIpcHandlerError::Rejected)?;
                Ok(ClipboardIpcResponse::Payload(Vec::new()))
            }
            ClipboardIpcRequest::ClearHistory => {
                clipboard.clear_history().map_err(map_clipboard_error)?;
                Ok(ClipboardIpcResponse::Payload(Vec::new()))
            }
            ClipboardIpcRequest::ListHistory { query } => {
                let entries = clipboard.history(query).map_err(map_clipboard_error)?;
                let count =
                    u16::try_from(entries.len()).map_err(|_| ClipboardIpcHandlerError::Failed)?;
                let mut output = count.to_be_bytes().to_vec();
                for entry in entries {
                    output.extend_from_slice(&entry.id.value().to_be_bytes());
                    output.extend_from_slice(&entry.created_at_unix_millis.to_be_bytes());
                    output.extend_from_slice(&entry.content_bytes.to_be_bytes());
                    output.push(
                        u8::try_from(entry.mime_types.len())
                            .map_err(|_| ClipboardIpcHandlerError::Failed)?,
                    );
                    for mime in &entry.mime_types {
                        put_string(&mut output, mime.as_str())?;
                    }
                    match entry.text_preview {
                        Some(preview) => {
                            output.push(1);
                            put_string(&mut output, &preview)?;
                        }
                        None => output.push(0),
                    }
                    if output.len() > super::CLIPBOARD_MAX_FRAME_BYTES {
                        return Err(ClipboardIpcHandlerError::Failed);
                    }
                }
                Ok(ClipboardIpcResponse::Payload(output))
            }
            ClipboardIpcRequest::ReadCurrent { mime_type } => {
                let stream = clipboard
                    .read_current(&mime_type)
                    .map_err(map_clipboard_error)?;
                Ok(ClipboardIpcResponse::Stream(stream))
            }
            ClipboardIpcRequest::ReadHistory { entry, mime_type } => {
                let stream = clipboard
                    .read_history(entry, &mime_type)
                    .map_err(map_clipboard_error)?;
                Ok(ClipboardIpcResponse::Stream(stream))
            }
        }
    }

    fn disconnect(&self, connection_id: u64) {
        SystemClipboardIpcHandler::disconnect(self, connection_id);
    }
}

struct BufferedClipboardSource {
    // History snapshots share the immutable staged payload instead of cloning
    // potentially tens of MiB for every representation.
    representations: Arc<HashMap<ClipboardMimeType, Vec<u8>>>,
}

impl ClipboardWriteSource for BufferedClipboardSource {
    fn stream(
        &self,
        mime_type: &ClipboardMimeType,
        sink: ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        let bytes = self
            .representations
            .get(mime_type)
            .ok_or(ClipboardError::UnsupportedMimeType)?;
        for chunk in bytes.chunks(MAX_CLIPBOARD_CHUNK_BYTES) {
            if sink.is_cancelled() {
                return Err(ClipboardError::TransferClosed);
            }
            sink.send_chunk(chunk.to_vec())?;
        }
        Ok(())
    }

    fn history_snapshot(&self) -> Option<Arc<dyn ClipboardWriteSource>> {
        Some(Arc::new(Self {
            representations: Arc::clone(&self.representations),
        }))
    }
}

fn put_string(output: &mut Vec<u8>, value: &str) -> Result<(), ClipboardIpcHandlerError> {
    let bytes = value.as_bytes();
    let length = u16::try_from(bytes.len()).map_err(|_| ClipboardIpcHandlerError::Failed)?;
    output.extend_from_slice(&length.to_be_bytes());
    output.extend_from_slice(bytes);
    Ok(())
}

fn map_clipboard_error(error: ClipboardError) -> ClipboardIpcHandlerError {
    match error {
        ClipboardError::PermissionRequired => ClipboardIpcHandlerError::PermissionRequired,
        ClipboardError::PermissionDenied
        | ClipboardError::InvalidMimeType
        | ClipboardError::InvalidOffer
        | ClipboardError::DuplicateMimeType
        | ClipboardError::UnsupportedMimeType
        | ClipboardError::TransferTooLarge
        | ClipboardError::ChunkTooLarge
        | ClipboardError::OfferChanged => ClipboardIpcHandlerError::Rejected,
        ClipboardError::ProviderUnavailable
        | ClipboardError::TooManyTransfers
        | ClipboardError::TransferClosed => ClipboardIpcHandlerError::Unavailable,
        ClipboardError::TransportFailure => ClipboardIpcHandlerError::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_desktop_api::clipboard::{ClipboardContentClassification, ClipboardMimeType};

    fn offer() -> ClipboardWriteOffer {
        ClipboardWriteOffer::new_classified(
            vec![ClipboardMimeType::new("text/plain").unwrap()],
            ClipboardContentClassification::General,
        )
        .unwrap()
    }

    fn begin(handler: &SystemClipboardIpcHandler, connection: u64) -> u64 {
        match handler.begin_write(connection, offer()).unwrap() {
            ClipboardIpcResponse::Payload(bytes) => u64::from_be_bytes(bytes.try_into().unwrap()),
            ClipboardIpcResponse::Stream(_) => panic!("BeginWrite must return a transfer ID"),
        }
    }

    #[test]
    fn history_snapshot_shares_immutable_staged_representations() {
        let representations = Arc::new(HashMap::from([(
            ClipboardMimeType::new("text/plain").unwrap(),
            vec![b'x'; 1024],
        )]));
        let source = BufferedClipboardSource {
            representations: Arc::clone(&representations),
        };

        let snapshot = source
            .history_snapshot()
            .expect("general content is snapshotable");

        assert_eq!(Arc::strong_count(&representations), 3);
        drop(snapshot);
        assert_eq!(Arc::strong_count(&representations), 2);
    }

    #[test]
    fn pending_write_is_bound_to_its_authenticated_connection() {
        let handler = SystemClipboardIpcHandler::new();
        let transfer_id = begin(&handler, 10);
        assert!(matches!(
            handler.write_chunk(
                11,
                transfer_id,
                ClipboardMimeType::new("text/plain").unwrap(),
                b"not yours".to_vec(),
            ),
            Err(ClipboardIpcHandlerError::Rejected)
        ));
        assert_eq!(handler.writes.lock().unwrap().len(), 1);
    }

    #[test]
    fn write_rejects_mime_types_not_declared_by_the_offer() {
        let handler = SystemClipboardIpcHandler::new();
        let transfer_id = begin(&handler, 10);
        assert!(matches!(
            handler.write_chunk(
                10,
                transfer_id,
                ClipboardMimeType::new("text/html").unwrap(),
                b"<b>unexpected</b>".to_vec(),
            ),
            Err(ClipboardIpcHandlerError::Rejected)
        ));
    }

    #[test]
    fn disconnect_discards_only_that_connections_pending_writes() {
        let handler = SystemClipboardIpcHandler::new();
        handler.begin_write(10, offer()).unwrap();
        handler.begin_write(11, offer()).unwrap();
        handler.disconnect(10);
        let writes = handler.writes.lock().unwrap();
        assert_eq!(writes.len(), 1);
        assert!(writes.keys().all(|(connection, _)| *connection == 11));
    }

    #[test]
    fn concurrent_connections_cannot_exceed_global_pending_write_limit() {
        let handler = Arc::new(SystemClipboardIpcHandler::new());
        let workers = 64_u64;
        let mut threads = Vec::new();

        for connection in 1..=workers {
            let handler = Arc::clone(&handler);
            threads.push(std::thread::spawn(move || {
                handler.begin_write(connection, offer()).is_ok()
            }));
        }

        let accepted = threads
            .into_iter()
            .map(|worker| worker.join().expect("worker panicked"))
            .filter(|accepted| *accepted)
            .count();
        assert_eq!(accepted, MAX_PENDING_WRITES_GLOBAL);
        assert_eq!(
            handler.writes.lock().unwrap().len(),
            MAX_PENDING_WRITES_GLOBAL
        );
    }

    #[test]
    fn concurrent_requests_from_one_connection_respect_its_slot_limit() {
        let handler = Arc::new(SystemClipboardIpcHandler::new());
        let mut threads = Vec::new();

        for _ in 0..32 {
            let handler = Arc::clone(&handler);
            threads.push(std::thread::spawn(move || {
                handler.begin_write(900, offer()).is_ok()
            }));
        }

        let accepted = threads
            .into_iter()
            .map(|worker| worker.join().expect("worker panicked"))
            .filter(|accepted| *accepted)
            .count();
        assert_eq!(accepted, MAX_PENDING_WRITES_PER_CONNECTION);
        assert_eq!(
            handler.writes.lock().unwrap().len(),
            MAX_PENDING_WRITES_PER_CONNECTION
        );
    }

    #[test]
    fn one_connection_cannot_monopolize_pending_write_slots() {
        let handler = SystemClipboardIpcHandler::new();
        for _ in 0..MAX_PENDING_WRITES_PER_CONNECTION {
            handler.begin_write(77, offer()).unwrap();
        }

        assert!(matches!(
            handler.begin_write(77, offer()),
            Err(ClipboardIpcHandlerError::Unavailable)
        ));
        assert_eq!(
            handler.writes.lock().unwrap().len(),
            MAX_PENDING_WRITES_PER_CONNECTION
        );
    }

    #[test]
    fn pending_write_memory_is_bounded_per_connection_and_globally() {
        assert!(MAX_PENDING_WRITE_BYTES_PER_CONNECTION <= MAX_PENDING_WRITE_BYTES_GLOBAL);
        assert!(MAX_PENDING_WRITE_BYTES_GLOBAL < MAX_CLIPBOARD_TRANSFER_BYTES);
        assert!(MAX_PENDING_WRITES_PER_CONNECTION <= MAX_PENDING_WRITES_GLOBAL);
    }
}
