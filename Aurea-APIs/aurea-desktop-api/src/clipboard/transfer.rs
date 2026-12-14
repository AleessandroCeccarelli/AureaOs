// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded, cancellable streaming primitives for clipboard payloads.

use super::{
    CLIPBOARD_TRANSFER_QUEUE_CHUNKS, ClipboardError, MAX_CLIPBOARD_CHUNK_BYTES,
    MAX_CLIPBOARD_TRANSFER_BYTES,
};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use std::time::Duration;

/// One bounded event in an incremental clipboard transfer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardTransferEvent {
    Chunk(Vec<u8>),
    Finished,
    Failed(ClipboardError),
}

/// Consumer side of a bounded clipboard read stream.
pub struct ClipboardReadStream {
    receiver: Receiver<ClipboardTransferEvent>,
    cancelled: Arc<AtomicBool>,
    cancellation_error: Arc<Mutex<Option<ClipboardError>>>,
    cancellation_reported: AtomicBool,
    finished: AtomicBool,
}

impl ClipboardReadStream {
    /// Returns whether the provider or consumer has cancelled this transfer.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    fn take_cancellation(&self) -> Option<ClipboardTransferEvent> {
        if !self.cancelled.load(Ordering::Acquire)
            || self.cancellation_reported.swap(true, Ordering::AcqRel)
        {
            return None;
        }

        // Cancellation takes precedence over queued payload chunks. Discard
        // pending data so callers cannot continue consuming after revocation.
        while self.receiver.try_recv().is_ok() {}
        let error = self
            .cancellation_error
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
            .unwrap_or(ClipboardError::TransferClosed);
        Some(ClipboardTransferEvent::Failed(error))
    }

    /// Polls without blocking the caller's event loop.
    pub fn try_recv(&self) -> Result<ClipboardTransferEvent, TryRecvError> {
        if let Some(event) = self.take_cancellation() {
            return Ok(event);
        }
        match self.receiver.try_recv() {
            Ok(event) => {
                if matches!(
                    &event,
                    ClipboardTransferEvent::Finished | ClipboardTransferEvent::Failed(_)
                ) {
                    self.finished.store(true, Ordering::Release);
                }
                Ok(self.take_cancellation().unwrap_or(event))
            }
            Err(error) => match self.take_cancellation() {
                Some(event) => Ok(event),
                None => Err(error),
            },
        }
    }

    /// Waits on a worker thread, never on a graphical event loop.
    pub fn recv_timeout(
        &self,
        timeout: Duration,
    ) -> Result<ClipboardTransferEvent, mpsc::RecvTimeoutError> {
        if let Some(event) = self.take_cancellation() {
            return Ok(event);
        }
        match self.receiver.recv_timeout(timeout) {
            Ok(event) => {
                if matches!(
                    &event,
                    ClipboardTransferEvent::Finished | ClipboardTransferEvent::Failed(_)
                ) {
                    self.finished.store(true, Ordering::Release);
                }
                Ok(self.take_cancellation().unwrap_or(event))
            }
            Err(error) => match self.take_cancellation() {
                Some(event) => Ok(event),
                None => Err(error),
            },
        }
    }
}

/// Provider-side sender for an incremental clipboard read stream.
pub struct ClipboardTransferSender {
    sender: SyncSender<ClipboardTransferEvent>,
    terminal: Arc<AtomicBool>,
    completed: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
    cancellation_error: Arc<Mutex<Option<ClipboardError>>>,
    transferred_bytes: Arc<AtomicU64>,
    send_gate: Arc<Mutex<()>>,
}

impl Clone for ClipboardTransferSender {
    fn clone(&self) -> Self {
        Self {
            sender: self.sender.clone(),
            terminal: Arc::clone(&self.terminal),
            completed: Arc::clone(&self.completed),
            cancelled: Arc::clone(&self.cancelled),
            cancellation_error: Arc::clone(&self.cancellation_error),
            transferred_bytes: Arc::clone(&self.transferred_bytes),
            send_gate: Arc::clone(&self.send_gate),
        }
    }
}

impl Drop for ClipboardReadStream {
    fn drop(&mut self) {
        if !self.finished.load(Ordering::Acquire) && !self.cancelled.swap(true, Ordering::AcqRel) {
            *self
                .cancellation_error
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) =
                Some(ClipboardError::TransferClosed);
        }
    }
}

impl ClipboardTransferSender {
    /// Sends one bounded chunk, applying backpressure to the transfer worker.
    /// This may block and must never be called from a graphical event loop.
    pub fn send_chunk(&self, bytes: Vec<u8>) -> Result<(), ClipboardError> {
        if bytes.is_empty() || bytes.len() > MAX_CLIPBOARD_CHUNK_BYTES {
            return Err(ClipboardError::ChunkTooLarge);
        }
        let bytes_len = bytes.len();
        let mut event = ClipboardTransferEvent::Chunk(bytes);
        loop {
            let result = {
                let _gate = self
                    .send_gate
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if self.terminal.load(Ordering::Acquire) || self.cancelled.load(Ordering::Acquire) {
                    return Err(ClipboardError::TransferClosed);
                }
                let next_total = self
                    .transferred_bytes
                    .load(Ordering::Acquire)
                    .checked_add(bytes_len as u64)
                    .filter(|total| *total <= MAX_CLIPBOARD_TRANSFER_BYTES)
                    .ok_or(ClipboardError::TransferTooLarge)?;
                match self.sender.try_send(event) {
                    Ok(()) => {
                        self.transferred_bytes.store(next_total, Ordering::Release);
                        Ok(())
                    }
                    Err(error) => Err(error),
                }
            };

            match result {
                Ok(()) => return Ok(()),
                Err(TrySendError::Disconnected(_)) => {
                    return Err(ClipboardError::TransferClosed);
                }
                Err(TrySendError::Full(returned)) => {
                    event = returned;
                    // Retain bounded backpressure while remaining responsive
                    // to cancellation and receiver shutdown.
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        }
    }

    /// Attempts to send one bounded chunk without blocking.
    pub fn try_send_chunk(&self, bytes: Vec<u8>) -> Result<(), ClipboardError> {
        if bytes.is_empty() || bytes.len() > MAX_CLIPBOARD_CHUNK_BYTES {
            return Err(ClipboardError::ChunkTooLarge);
        }
        let _gate = self
            .send_gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if self.terminal.load(Ordering::Acquire) || self.cancelled.load(Ordering::Acquire) {
            return Err(ClipboardError::TransferClosed);
        }
        let next_total = self
            .transferred_bytes
            .load(Ordering::Acquire)
            .checked_add(bytes.len() as u64)
            .filter(|total| *total <= MAX_CLIPBOARD_TRANSFER_BYTES)
            .ok_or(ClipboardError::TransferTooLarge)?;
        self.sender
            .try_send(ClipboardTransferEvent::Chunk(bytes))
            .map(|()| self.transferred_bytes.store(next_total, Ordering::Release))
            .map_err(map_send_error)
    }

    /// Cancels an in-flight transfer and prevents any further payload chunks.
    ///
    /// Cancellation is non-blocking. If the bounded queue is full, the read
    /// stream observes the shared cancellation state before returning more data.
    pub fn cancel(&self, error: ClipboardError) -> Result<(), ClipboardError> {
        let _gate = self
            .send_gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if self.completed.load(Ordering::Acquire) || self.cancelled.load(Ordering::Acquire) {
            return Err(ClipboardError::TransferClosed);
        }
        self.terminal.store(true, Ordering::Release);
        *self
            .cancellation_error
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(error);
        self.cancelled.store(true, Ordering::Release);
        match self.sender.try_send(ClipboardTransferEvent::Failed(error)) {
            Ok(()) | Err(TrySendError::Full(_)) => Ok(()),
            Err(TrySendError::Disconnected(_)) => Err(ClipboardError::TransferClosed),
        }
    }

    /// Returns whether the consumer or provider has cancelled this transfer.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    pub fn finish(&self) -> Result<(), ClipboardError> {
        self.send_terminal(ClipboardTransferEvent::Finished)
    }

    pub fn fail(&self, error: ClipboardError) -> Result<(), ClipboardError> {
        self.send_terminal(ClipboardTransferEvent::Failed(error))
    }

    fn send_terminal(&self, mut event: ClipboardTransferEvent) -> Result<(), ClipboardError> {
        self.terminal
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| ClipboardError::TransferClosed)?;

        loop {
            let result = {
                let _gate = self
                    .send_gate
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if self.cancelled.load(Ordering::Acquire) {
                    return Err(ClipboardError::TransferClosed);
                }
                self.sender.try_send(event)
            };

            match result {
                Ok(()) => {
                    self.completed.store(true, Ordering::Release);
                    return Ok(());
                }
                Err(TrySendError::Disconnected(_)) => {
                    return Err(ClipboardError::TransferClosed);
                }
                Err(TrySendError::Full(returned)) => {
                    event = returned;
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        }
    }
}

fn map_send_error<T>(error: TrySendError<T>) -> ClipboardError {
    match error {
        TrySendError::Full(_) => ClipboardError::TransportFailure,
        TrySendError::Disconnected(_) => ClipboardError::TransferClosed,
    }
}

/// Creates a bounded stream for one MIME representation.
pub fn clipboard_read_stream() -> (ClipboardTransferSender, ClipboardReadStream) {
    let (sender, receiver) = mpsc::sync_channel(CLIPBOARD_TRANSFER_QUEUE_CHUNKS);
    let cancelled = Arc::new(AtomicBool::new(false));
    let cancellation_error = Arc::new(Mutex::new(None));
    let transferred_bytes = Arc::new(AtomicU64::new(0));
    (
        ClipboardTransferSender {
            sender,
            terminal: Arc::new(AtomicBool::new(false)),
            completed: Arc::new(AtomicBool::new(false)),
            cancelled: Arc::clone(&cancelled),
            cancellation_error: Arc::clone(&cancellation_error),
            transferred_bytes: Arc::clone(&transferred_bytes),
            send_gate: Arc::new(Mutex::new(())),
        },
        ClipboardReadStream {
            receiver,
            cancelled,
            cancellation_error,
            cancellation_reported: AtomicBool::new(false),
            finished: AtomicBool::new(false),
        },
    )
}

/// Trusted in-process provider contract shared by Shell and compositor.
///
/// This is a trusted in-process capability, not an application-facing IPC
/// endpoint. The compositor maps authenticated Wayland client identities to
/// provider-issued IDs, and this provider enforces independent read/write
/// grants. A future Shell permission surface may change those grants; it must
/// never expose this capability directly to untrusted processes. An offer ID
/// is a freshness token, not an authorization credential. Providers must

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipboard::{
        ClipboardMimeType, ClipboardOffer, ClipboardOfferId, ClipboardWriteOffer,
        MAX_CLIPBOARD_MIME_TYPES,
    };

    #[test]
    fn mime_types_are_validated_and_preserved() {
        let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
        assert_eq!(mime.as_str(), "text/plain;charset=utf-8");

        let quoted_parameter =
            ClipboardMimeType::new(r#"text/plain;name="Aurea OS clipboard""#).unwrap();
        assert_eq!(
            quoted_parameter.as_str(),
            r#"text/plain;name="Aurea OS clipboard""#
        );

        assert_eq!(
            ClipboardMimeType::new("text plain"),
            Err(ClipboardError::InvalidMimeType)
        );
        assert_eq!(
            ClipboardMimeType::new("text/"),
            Err(ClipboardError::InvalidMimeType)
        );
    }

    #[test]
    fn offers_reject_empty_duplicate_and_oversized_mime_lists() {
        let plain = ClipboardMimeType::new("text/plain").unwrap();
        assert_eq!(
            ClipboardOffer::new(ClipboardOfferId::from_provider(1), vec![]),
            Err(ClipboardError::InvalidOffer)
        );
        assert_eq!(
            ClipboardWriteOffer::new(vec![plain.clone(), plain]),
            Err(ClipboardError::DuplicateMimeType)
        );
        let mimes = (0..=MAX_CLIPBOARD_MIME_TYPES)
            .map(|index| ClipboardMimeType::new(format!("application/x-{index}")).unwrap())
            .collect();
        assert_eq!(
            ClipboardWriteOffer::new(mimes),
            Err(ClipboardError::InvalidOffer)
        );
    }

    #[test]
    fn bounded_stream_delivers_chunks_and_explicit_completion() {
        let (sender, stream) = clipboard_read_stream();
        sender.send_chunk(b"hello".to_vec()).unwrap();
        sender.finish().unwrap();
        assert_eq!(
            stream.recv_timeout(Duration::from_secs(1)).unwrap(),
            ClipboardTransferEvent::Chunk(b"hello".to_vec())
        );
        assert_eq!(
            stream.recv_timeout(Duration::from_secs(1)).unwrap(),
            ClipboardTransferEvent::Finished
        );
    }

    #[test]
    fn dropping_a_read_stream_cancels_the_producer() {
        let (sender, stream) = clipboard_read_stream();
        drop(stream);

        assert!(sender.is_cancelled());
        assert_eq!(
            sender.send_chunk(vec![1]),
            Err(ClipboardError::TransferClosed)
        );
    }

    #[test]
    fn stream_rejects_payloads_that_exceed_the_total_transfer_limit() {
        let (sender, stream) = clipboard_read_stream();
        sender
            .transferred_bytes
            .store(MAX_CLIPBOARD_TRANSFER_BYTES - 1, Ordering::Release);

        assert_eq!(
            sender.send_chunk(vec![1, 2]),
            Err(ClipboardError::TransferTooLarge)
        );
        assert_eq!(stream.try_recv(), Err(TryRecvError::Empty));
    }

    #[test]
    fn cancelled_stream_reports_reason_and_rejects_future_chunks() {
        let (sender, stream) = clipboard_read_stream();
        sender.cancel(ClipboardError::PermissionDenied).unwrap();

        assert_eq!(
            stream.try_recv().unwrap(),
            ClipboardTransferEvent::Failed(ClipboardError::PermissionDenied)
        );
        assert_eq!(
            sender.try_send_chunk(vec![1]),
            Err(ClipboardError::TransferClosed)
        );
    }

    #[test]
    fn stream_rejects_empty_and_oversized_chunks() {
        let (sender, _stream) = clipboard_read_stream();
        assert_eq!(
            sender.try_send_chunk(vec![]),
            Err(ClipboardError::ChunkTooLarge)
        );
        assert_eq!(
            sender.try_send_chunk(vec![0; MAX_CLIPBOARD_CHUNK_BYTES + 1]),
            Err(ClipboardError::ChunkTooLarge)
        );
    }

    #[test]
    fn transfer_backpressure_is_bounded_and_disconnect_is_reported() {
        let (sender, stream) = clipboard_read_stream();
        for _ in 0..CLIPBOARD_TRANSFER_QUEUE_CHUNKS {
            sender.try_send_chunk(vec![1]).unwrap();
        }
        assert_eq!(
            sender.try_send_chunk(vec![2]),
            Err(ClipboardError::TransportFailure)
        );
        drop(stream);
        assert_eq!(
            sender.try_send_chunk(vec![3]),
            Err(ClipboardError::TransferClosed)
        );
    }
}
