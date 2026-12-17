// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Reusable UTF-8 clipboard operations for every AureaOS application.

use std::sync::Arc;

use super::{
    ApplicationClipboard, ClipboardContentClassification, ClipboardError, ClipboardMimeType,
    ClipboardOfferId, ClipboardReadStream, ClipboardTransferSender, ClipboardWriteOffer,
    ClipboardWriteSource, MAX_CLIPBOARD_CHUNK_BYTES, MAX_CLIPBOARD_TRANSFER_BYTES,
};

/// Text MIME representations published for broad Wayland application
/// interoperability, including the established UTF8_STRING selection atom.
pub const CLIPBOARD_TEXT_MIME_TYPES: [&str; 5] = [
    "text/plain;charset=utf-8",
    "text/plain;charset=UTF-8",
    "text/plain",
    "UTF8_STRING",
    "TEXT",
];

/// Immutable UTF-8 payload source shared by all first-party applications.
#[derive(Clone)]
pub struct ClipboardTextSource {
    bytes: Arc<[u8]>,
}

impl ClipboardTextSource {
    /// Creates a bounded immutable source. Empty text is a valid clipboard value.
    pub fn new(text: impl AsRef<str>) -> Result<Self, ClipboardError> {
        let bytes = text.as_ref().as_bytes();
        if bytes.len() as u64 > MAX_CLIPBOARD_TRANSFER_BYTES {
            return Err(ClipboardError::TransferTooLarge);
        }
        Ok(Self {
            bytes: Arc::from(bytes),
        })
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
}

impl ClipboardWriteSource for ClipboardTextSource {
    fn stream(
        &self,
        _mime_type: &ClipboardMimeType,
        sink: ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        for chunk in self.bytes.chunks(MAX_CLIPBOARD_CHUNK_BYTES) {
            if sink.is_cancelled() {
                return Err(ClipboardError::TransferClosed);
            }
            sink.send_chunk(chunk.to_vec())?;
        }
        Ok(())
    }

    fn history_snapshot(&self) -> Option<Arc<dyn ClipboardWriteSource>> {
        Some(Arc::new(self.clone()))
    }
}

/// Convenience methods implemented for every application clipboard capability.
///
/// These helpers do not bypass authorization: publication and reads still go
/// through the capability's normal checked operations. Reads return a stream
/// and must be collected on a worker, never on a graphical event loop.
pub trait ApplicationClipboardTextExt {
    fn write_text(
        &self,
        text: &str,
        classification: ClipboardContentClassification,
    ) -> Result<ClipboardOfferId, ClipboardError>;

    fn request_text_paste(&self) -> Result<ClipboardReadStream, ClipboardError>;
}

impl<T> ApplicationClipboardTextExt for T
where
    T: ApplicationClipboard + ?Sized,
{
    fn write_text(
        &self,
        text: &str,
        classification: ClipboardContentClassification,
    ) -> Result<ClipboardOfferId, ClipboardError> {
        let source = Arc::new(ClipboardTextSource::new(text)?);
        let mime_types = CLIPBOARD_TEXT_MIME_TYPES
            .iter()
            .map(|value| ClipboardMimeType::new(*value))
            .collect::<Result<Vec<_>, _>>()?;
        let offer = ClipboardWriteOffer::new_classified(mime_types, classification)?;
        self.write(offer, source)
    }

    fn request_text_paste(&self) -> Result<ClipboardReadStream, ClipboardError> {
        let offer = self
            .current()?
            .ok_or(ClipboardError::ProviderUnavailable)?;
        let mime_type = CLIPBOARD_TEXT_MIME_TYPES
            .iter()
            .find_map(|preferred| {
                offer
                    .mime_types()
                    .iter()
                    .find(|offered| offered.as_str().eq_ignore_ascii_case(preferred))
                    .cloned()
            })
            .or_else(|| {
                offer
                    .mime_types()
                    .iter()
                    .find(|offered| offered.is_supported_utf8_text())
                    .cloned()
            })
            .ok_or(ClipboardError::UnsupportedMimeType)?;
        self.read_current(&mime_type)
    }
}


/// Collects a text paste stream into UTF-8.
///
/// This function blocks while receiving bounded chunks. Run it on a worker
/// thread, then pass the returned string to the focused text control on its
/// UI thread. The destination is updated only after the complete stream has
/// finished and the entire payload has been validated as UTF-8.
pub fn collect_text_paste(
    stream: ClipboardReadStream,
) -> Result<String, ClipboardError> {
    collect_text_paste_with_limits(
        stream,
        std::time::Duration::from_secs(30),
        MAX_CLIPBOARD_TRANSFER_BYTES as usize,
    )
}

/// Collects a text paste stream with an explicit idle timeout.
pub fn collect_text_paste_with_timeout(
    stream: ClipboardReadStream,
    idle_timeout: std::time::Duration,
) -> Result<String, ClipboardError> {
    collect_text_paste_with_limits(stream, idle_timeout, MAX_CLIPBOARD_TRANSFER_BYTES as usize)
}

/// Collects a text paste stream while checking cancellation at a short interval.
///
/// The idle timeout is reset whenever a payload chunk arrives. The caller's
/// cancellation token is checked before each receive and at every poll interval.
pub fn collect_text_paste_cancellable(
    stream: ClipboardReadStream,
    idle_timeout: std::time::Duration,
    poll_interval: std::time::Duration,
    max_bytes: usize,
    cancellation: Arc<std::sync::atomic::AtomicBool>,
) -> Result<String, ClipboardError> {
    use super::ClipboardTransferEvent;
    use std::time::Instant;

    if poll_interval.is_zero() || idle_timeout.is_zero() {
        return Err(ClipboardError::TransportFailure);
    }

    let mut bytes = Vec::new();
    let mut last_activity = Instant::now();
    loop {
        if cancellation.load(std::sync::atomic::Ordering::Acquire) || stream.is_cancelled() {
            return Err(ClipboardError::TransferClosed);
        }
        let wait = poll_interval.min(idle_timeout.saturating_sub(last_activity.elapsed()));
        match stream.recv_timeout(wait) {
            Ok(ClipboardTransferEvent::Chunk(chunk)) => {
                let next_len = bytes
                    .len()
                    .checked_add(chunk.len())
                    .filter(|length| *length <= max_bytes)
                    .ok_or(ClipboardError::TransferTooLarge)?;
                bytes.reserve(next_len.saturating_sub(bytes.len()));
                bytes.extend_from_slice(&chunk);
                last_activity = Instant::now();
            }
            Ok(ClipboardTransferEvent::Finished) => {
                return String::from_utf8(bytes).map_err(|_| ClipboardError::TransportFailure);
            }
            Ok(ClipboardTransferEvent::Failed(error)) => return Err(error),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if cancellation.load(std::sync::atomic::Ordering::Acquire) || stream.is_cancelled() {
                    return Err(ClipboardError::TransferClosed);
                }
                if last_activity.elapsed() >= idle_timeout {
                    return Err(ClipboardError::TransportFailure);
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                return Err(ClipboardError::TransferClosed);
            }
        }
    }
}

/// Collects a text paste stream with explicit timeout and destination size limit.
///
/// Use from a worker thread. A timeout or size violation leaves the destination
/// control unchanged because no partial string is returned.
pub fn collect_text_paste_with_limits(
    stream: ClipboardReadStream,
    idle_timeout: std::time::Duration,
    max_bytes: usize,
) -> Result<String, ClipboardError> {
    use std::sync::mpsc::RecvTimeoutError;

    let mut bytes = Vec::new();
    loop {
        match stream.recv_timeout(idle_timeout) {
            Ok(super::ClipboardTransferEvent::Chunk(chunk)) => {
                let next_len = bytes
                    .len()
                    .checked_add(chunk.len())
                    .filter(|length| *length <= max_bytes)
                    .ok_or(ClipboardError::TransferTooLarge)?;
                bytes.reserve(next_len.saturating_sub(bytes.len()));
                bytes.extend_from_slice(&chunk);
            }
            Ok(super::ClipboardTransferEvent::Finished) => {
                return String::from_utf8(bytes).map_err(|_| ClipboardError::TransportFailure);
            }
            Ok(super::ClipboardTransferEvent::Failed(error)) => return Err(error),
            Err(RecvTimeoutError::Timeout) if stream.is_cancelled() => {
                return Err(ClipboardError::TransferClosed);
            }
            Err(RecvTimeoutError::Timeout) => return Err(ClipboardError::TransportFailure),
            Err(RecvTimeoutError::Disconnected) => return Err(ClipboardError::TransferClosed),
        }
    }
}


#[cfg(test)]
#[path = "../../tests/unit/clipboard_text_tests.rs"]
mod tests;
