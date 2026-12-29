// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! The lease the history worker reads a selection from.

use std::{
    collections::HashMap,
    io::Read,
    os::unix::net::UnixStream,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use aurea_desktop_api::clipboard::{
    ClipboardError, ClipboardMimeType, ClipboardTransferSender, ClipboardWriteSource,
    MAX_CLIPBOARD_CHUNK_BYTES, MAX_CLIPBOARD_TRANSFER_BYTES,
};

/// How long the owner may stay silent while it writes before the copy is
/// given up. An application that never answers costs a worker thread this
/// long and nothing else.
pub const SELECTION_READ_IDLE_TIMEOUT: Duration = Duration::from_secs(5);

/// The read ends obtained from the selection's owner, one per type, kept
/// until the history worker reads them. The data travels through the pipes,
/// so the lease stays readable after a later copy replaces the selection.
pub struct SelectionStreamSource {
    streams: Mutex<HashMap<String, UnixStream>>,
    cancelled: AtomicBool,
    idle_timeout: Duration,
}

impl SelectionStreamSource {
    pub fn new(streams: Vec<(ClipboardMimeType, UnixStream)>) -> Self {
        Self::with_idle_timeout(streams, SELECTION_READ_IDLE_TIMEOUT)
    }

    pub fn with_idle_timeout(
        streams: Vec<(ClipboardMimeType, UnixStream)>,
        idle_timeout: Duration,
    ) -> Self {
        Self {
            streams: Mutex::new(
                streams
                    .into_iter()
                    .map(|(mime, stream)| (mime.as_str().to_ascii_lowercase(), stream))
                    .collect(),
            ),
            cancelled: AtomicBool::new(false),
            idle_timeout,
        }
    }

    fn take(&self, mime: &ClipboardMimeType) -> Option<UnixStream> {
        self.streams
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&mime.as_str().to_ascii_lowercase())
    }
}

impl ClipboardWriteSource for SelectionStreamSource {
    fn stream(
        &self,
        mime_type: &ClipboardMimeType,
        sink: ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        let mut stream = self
            .take(mime_type)
            .ok_or(ClipboardError::UnsupportedMimeType)?;
        stream
            .set_read_timeout(Some(self.idle_timeout))
            .map_err(|_| ClipboardError::TransportFailure)?;

        let mut total = 0_u64;
        let mut buffer = vec![0_u8; MAX_CLIPBOARD_CHUNK_BYTES];
        loop {
            if self.cancelled.load(Ordering::Acquire) || sink.is_cancelled() {
                return Err(ClipboardError::TransferClosed);
            }
            match stream.read(&mut buffer) {
                Ok(0) => return Ok(()),
                Ok(read) => {
                    total += read as u64;
                    if total > MAX_CLIPBOARD_TRANSFER_BYTES {
                        return Err(ClipboardError::TransferTooLarge);
                    }
                    sink.send_chunk(buffer[..read].to_vec())?;
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return Err(ClipboardError::TransferClosed),
            }
        }
    }

    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        self.streams
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    fn is_valid(&self) -> bool {
        !self.cancelled.load(Ordering::Acquire)
    }
}
