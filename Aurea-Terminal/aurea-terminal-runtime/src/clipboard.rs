// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Runtime
// Copyright (C) 2026 Alessandro Ceccarelli

//! Clipboard bridge for terminal text copy and paste.
//!
//! The bridge talks only to AureaOS's shared clipboard contract. It does not
//! bypass provider permissions, retain clipboard history, or access Wayland.
//! Clipboard reads are streamed and must be collected on a worker thread.

use std::sync::Arc;
use std::time::Duration;

use aurea_desktop_api::clipboard::{
    ApplicationClipboard, ClipboardContentClassification, ClipboardError, ClipboardMimeType,
    ClipboardReadStream, ClipboardTransferEvent, ClipboardTransferSender, ClipboardWriteOffer,
    ClipboardWriteSource, MAX_CLIPBOARD_CHUNK_BYTES,
};
use aurea_terminal_screen::{TerminalScreen, TerminalSelection};

/// Maximum clipboard text Aurea Terminal will collect for one paste.
pub const MAX_TERMINAL_CLIPBOARD_TEXT_BYTES: usize = 16 * 1024 * 1024;
/// Idle timeout while collecting a clipboard text transfer on a worker.
pub const TERMINAL_CLIPBOARD_READ_TIMEOUT: Duration = Duration::from_secs(30);

// Prefer modern MIME types, while advertising UTF8_STRING for clients that
// still use the established Wayland/X11 text-selection atom.
const TEXT_MIME_TYPES: [&str; 3] = ["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"];

struct TextClipboardSource {
    text: Arc<[u8]>,
}

impl ClipboardWriteSource for TextClipboardSource {
    fn history_snapshot(&self) -> Option<Arc<dyn ClipboardWriteSource>> {
        Some(Arc::new(Self {
            text: Arc::clone(&self.text),
        }))
    }

    fn stream(
        &self,
        _mime_type: &ClipboardMimeType,
        sink: ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        for chunk in self.text.chunks(MAX_CLIPBOARD_CHUNK_BYTES) {
            if sink.is_cancelled() {
                return Err(ClipboardError::TransferClosed);
            }
            sink.send_chunk(chunk.to_vec())?;
        }
        Ok(())
    }
}

/// Shared clipboard operations used by Aurea Terminal frontends.
pub struct TerminalClipboard {
    provider: Arc<dyn ApplicationClipboard>,
}

impl TerminalClipboard {
    /// Attach the capability-checked application Clipboard API.
    pub fn new(provider: Arc<dyn ApplicationClipboard>) -> Self {
        Self { provider }
    }

    /// Copy the current visible-grid selection through the shared clipboard.
    ///
    /// Returns `Ok(false)` when the selection is empty. Text extraction stays
    /// in the renderer-independent screen model; this bridge owns transport only.
    pub fn copy_selection(
        &self,
        selection: &TerminalSelection,
        screen: &TerminalScreen,
    ) -> Result<bool, ClipboardError> {
        if selection.is_empty() {
            return Ok(false);
        }
        let text = selection.selected_text(screen);
        if text.is_empty() {
            return Ok(false);
        }
        self.copy_text(&text)?;
        Ok(true)
    }

    /// Copy a selection whose row coordinates include retained scrollback.
    pub fn copy_history_selection(
        &self,
        selection: &TerminalSelection,
        screen: &TerminalScreen,
    ) -> Result<bool, ClipboardError> {
        if selection.is_empty() {
            return Ok(false);
        }
        let text = selection.selected_history_text(screen);
        if text.is_empty() {
            return Ok(false);
        }
        self.copy_text(&text)?;
        Ok(true)
    }

    /// Publish UTF-8 text through the system clipboard service.
    ///
    /// The provider owns the source after publication and streams it on demand.
    pub fn copy_text(&self, text: &str) -> Result<(), ClipboardError> {
        if text.len() > MAX_TERMINAL_CLIPBOARD_TEXT_BYTES {
            return Err(ClipboardError::TransferTooLarge);
        }
        let bytes: Arc<[u8]> = Arc::from(text.as_bytes());

        let mime_types = TEXT_MIME_TYPES
            .iter()
            .map(|candidate| ClipboardMimeType::new(*candidate))
            .collect::<Result<Vec<_>, _>>()?;
        let offer = ClipboardWriteOffer::new_classified(
            mime_types,
            ClipboardContentClassification::General,
        )?;
        let source = Arc::new(TextClipboardSource { text: bytes });
        self.provider.write(offer, source)?;
        Ok(())
    }

    /// Start a text read without waiting for clipboard data.
    ///
    /// PermissionRequired and PermissionDenied are intentionally returned to
    /// the caller. The Shell permission UI must resolve consent; this bridge
    /// never silently grants clipboard access.
    pub fn request_text_paste(&self) -> Result<ClipboardReadStream, ClipboardError> {
        let offer = self
            .provider
            .current()?
            .ok_or(ClipboardError::ProviderUnavailable)?;
        let mime_type = TEXT_MIME_TYPES
            .iter()
            .find_map(|candidate| {
                let mime = ClipboardMimeType::new(*candidate).ok()?;
                offer.supports(&mime).then_some(mime)
            })
            .ok_or(ClipboardError::UnsupportedMimeType)?;

        self.provider.read_current(&mime_type)
    }

    /// Collect a previously requested text stream on a worker thread.
    ///
    /// This method blocks while waiting for chunks and must never run on the
    /// compositor or graphical event loop. The returned string can then be
    /// passed to TerminalRuntime::paste, which applies bracketed-paste mode.
    pub fn collect_text(stream: ClipboardReadStream) -> Result<String, ClipboardError> {
        let mut bytes = Vec::new();
        loop {
            match stream.recv_timeout(TERMINAL_CLIPBOARD_READ_TIMEOUT) {
                Ok(ClipboardTransferEvent::Chunk(chunk)) => {
                    let next_len = bytes
                        .len()
                        .checked_add(chunk.len())
                        .filter(|length| *length <= MAX_TERMINAL_CLIPBOARD_TEXT_BYTES)
                        .ok_or(ClipboardError::TransferTooLarge)?;
                    bytes.reserve(next_len.saturating_sub(bytes.len()));
                    bytes.extend_from_slice(&chunk);
                }
                Ok(ClipboardTransferEvent::Finished) => {
                    return String::from_utf8(bytes).map_err(|_| ClipboardError::TransportFailure);
                }
                Ok(ClipboardTransferEvent::Failed(error)) => return Err(error),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    return Err(ClipboardError::TransportFailure);
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(ClipboardError::TransferClosed);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_text_offer_advertises_modern_and_legacy_utf8_formats() {
        let mime_types = TEXT_MIME_TYPES
            .iter()
            .map(|candidate| ClipboardMimeType::new(*candidate).unwrap())
            .collect::<Vec<_>>();
        let offer = ClipboardWriteOffer::new_classified(
            mime_types,
            ClipboardContentClassification::General,
        )
        .unwrap();

        assert_eq!(offer.mime_types().len(), 3);
        assert_eq!(offer.mime_types()[0].as_str(), "text/plain;charset=utf-8");
        assert_eq!(offer.mime_types()[1].as_str(), "text/plain");
        assert_eq!(offer.mime_types()[2].as_str(), "UTF8_STRING");
    }
}
