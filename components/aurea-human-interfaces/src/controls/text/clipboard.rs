// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared editing semantics for text controls.
//!
//! The host supplies the standard Wayland data-device adapter. This module
//! owns text editing behavior only; it does not own Clipboard transport.

use std::sync::{Arc, atomic::AtomicBool};

pub use aurea_desktop_api::clipboard::{
    TextClipboardBackend, TextClipboardError, TextPasteReceiver, TextPublishReceiver,
};

use super::TextBuffer;

/// Result of dispatching a shared Edit menu or context-menu command.
pub enum TextClipboardCommandResult {
    Applied,
    NoChange,
    Paste(TextPasteReceiver),
    Unsupported,
}

/// Clipboard actions bound to one native text control.
pub struct TextClipboardActions {
    clipboard: Arc<dyn TextClipboardBackend>,
}

impl TextClipboardActions {
    pub fn new(clipboard: Arc<dyn TextClipboardBackend>) -> Self {
        Self { clipboard }
    }

    /// Request publication of the selected text. Success is reported only
    /// after the host installs the source and flushes the Wayland request.
    /// Wayland does not provide a separate compositor ownership acknowledgement.
    pub fn request_publish(
        &self,
        buffer: &TextBuffer,
        cancellation: Arc<AtomicBool>,
    ) -> Result<Option<TextPublishReceiver>, TextClipboardError> {
        let Some(text) = buffer.copy_selection() else {
            return Ok(None);
        };
        self.clipboard
            .request_text_publish(text, cancellation)
            .map(Some)
    }

    pub fn can_paste_text(&self) -> bool {
        self.clipboard.has_text()
    }

    pub fn request_paste(
        &self,
        cancellation: Arc<AtomicBool>,
    ) -> Result<TextPasteReceiver, TextClipboardError> {
        self.clipboard.request_text_paste(cancellation)
    }

    pub fn apply_paste(buffer: &mut TextBuffer, text: &str) {
        buffer.paste_text(text);
    }

    /// Synchronous execution intentionally excludes Copy, Cut and Paste.
    /// They require the editor's cancellable asynchronous completion path.
    pub fn execute(
        &self,
        command: aurea_desktop_api::menus::MenuCommand,
        buffer: &mut TextBuffer,
    ) -> TextClipboardCommandResult {
        use aurea_desktop_api::menus::MenuCommand;
        match command {
            MenuCommand::Undo => {
                if buffer.undo() {
                    TextClipboardCommandResult::Applied
                } else {
                    TextClipboardCommandResult::NoChange
                }
            }
            MenuCommand::Redo => {
                if buffer.redo() {
                    TextClipboardCommandResult::Applied
                } else {
                    TextClipboardCommandResult::NoChange
                }
            }
            MenuCommand::SelectAll => {
                if buffer.text().is_empty() {
                    TextClipboardCommandResult::NoChange
                } else {
                    buffer.select_all();
                    TextClipboardCommandResult::Applied
                }
            }
            MenuCommand::DeleteSelection => {
                if buffer.delete_selection() {
                    TextClipboardCommandResult::Applied
                } else {
                    TextClipboardCommandResult::NoChange
                }
            }
            MenuCommand::Copy | MenuCommand::Cut | MenuCommand::Paste => {
                TextClipboardCommandResult::Unsupported
            }
            _ => TextClipboardCommandResult::Unsupported,
        }
    }
}
