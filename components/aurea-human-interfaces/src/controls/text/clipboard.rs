// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared editing semantics for text controls.
//!
//! The host supplies the standard Wayland data-device adapter. This module
//! owns text editing behavior only; it does not own Clipboard transport.

use std::sync::{Arc, atomic::AtomicBool, mpsc};

use super::TextBuffer;

/// Result channel returned by the host after publishing a Wayland selection.
pub type TextPublishReceiver = mpsc::Receiver<Result<(), TextClipboardError>>;
/// Result channel returned by the host's asynchronous Wayland paste operation.
pub type TextPasteReceiver = mpsc::Receiver<Result<String, TextClipboardError>>;

/// Narrow adapter implemented by the platform host using its native
/// Wayland data-device integration.
pub trait TextClipboardBackend: Send + Sync {
    fn has_text(&self) -> bool;
    fn request_text_publish(
        &self,
        text: String,
        cancellation: Arc<AtomicBool>,
    ) -> Result<TextPublishReceiver, TextClipboardError>;
    fn request_text_paste(
        &self,
        cancellation: Arc<AtomicBool>,
    ) -> Result<TextPasteReceiver, TextClipboardError>;
}

/// Failure while applying a text-control Clipboard action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextClipboardError {
    Unavailable,
    TransferFailed,
}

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
    /// after the host confirms completion of the native Wayland offer.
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
            MenuCommand::Undo => if buffer.undo() {
                TextClipboardCommandResult::Applied
            } else {
                TextClipboardCommandResult::NoChange
            },
            MenuCommand::Redo => if buffer.redo() {
                TextClipboardCommandResult::Applied
            } else {
                TextClipboardCommandResult::NoChange
            },
            MenuCommand::SelectAll => {
                if buffer.text().is_empty() {
                    TextClipboardCommandResult::NoChange
                } else {
                    buffer.select_all();
                    TextClipboardCommandResult::Applied
                }
            }
            MenuCommand::DeleteSelection => if buffer.delete_selection() {
                TextClipboardCommandResult::Applied
            } else {
                TextClipboardCommandResult::NoChange
            },
            MenuCommand::Copy | MenuCommand::Cut | MenuCommand::Paste =>
                TextClipboardCommandResult::Unsupported,
            _ => TextClipboardCommandResult::Unsupported,
        }
    }
}
