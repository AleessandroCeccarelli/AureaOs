// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Runtime
// Copyright (C) 2026 Alessandro Ceccarelli

//! Clipboard bridge for terminal text copy and paste.
//!
//! The bridge uses the same application-facing text helpers as every AureaOS
//! application. Reads are streamed and must be collected on a worker thread.

use std::sync::Arc;
use std::time::Duration;

use aurea_desktop_api::clipboard::{
    collect_text_paste_with_limits, ApplicationClipboard, ApplicationClipboardTextExt,
    ClipboardError, ClipboardReadStream,
};
use aurea_terminal_screen::{TerminalScreen, TerminalSelection};

/// Maximum clipboard text Aurea Terminal will collect for one paste.
pub const MAX_TERMINAL_CLIPBOARD_TEXT_BYTES: usize = 16 * 1024 * 1024;
/// Idle timeout while collecting a clipboard text transfer on a worker.
pub const TERMINAL_CLIPBOARD_READ_TIMEOUT: Duration = Duration::from_secs(30);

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
    pub fn copy_text(&self, text: &str) -> Result<(), ClipboardError> {
        if text.len() > MAX_TERMINAL_CLIPBOARD_TEXT_BYTES {
            return Err(ClipboardError::TransferTooLarge);
        }
        // Terminal output is arbitrary command data and can contain secrets
        // (tokens, credentials, private paths or command arguments). A terminal
        // selection is therefore sensitive by default and must never be copied
        // into the optional clipboard history.
        self.provider.write_text(
            text,
            aurea_desktop_api::clipboard::ClipboardContentClassification::Sensitive,
        )?;
        Ok(())
    }

    /// Start a text read without waiting for clipboard data.
    ///
    /// PermissionRequired and PermissionDenied are intentionally returned to
    /// the caller. The Shell permission UI must resolve consent; this bridge
    /// never silently grants clipboard access.
    pub fn request_text_paste(&self) -> Result<ClipboardReadStream, ClipboardError> {
        self.provider.request_text_paste()
    }

    /// Collect a previously requested text stream on a worker thread.
    ///
    /// This method blocks while waiting for chunks and must never run on the
    /// compositor or graphical event loop. The returned string can then be
    /// passed to TerminalRuntime::paste, which applies bracketed-paste mode.
    pub fn collect_text(stream: ClipboardReadStream) -> Result<String, ClipboardError> {
        collect_text_paste_with_limits(
            stream,
            TERMINAL_CLIPBOARD_READ_TIMEOUT,
            MAX_TERMINAL_CLIPBOARD_TEXT_BYTES,
        )
    }
}

#[cfg(test)]
#[path = "../tests/unit/clipboard_tests.rs"]
mod tests;
