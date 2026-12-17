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

/// Result channel returned by the host's asynchronous Wayland paste operation.
pub type TextPasteReceiver = mpsc::Receiver<Result<String, TextClipboardError>>;

/// Narrow adapter implemented by the platform host using its native
/// Wayland data-device integration.
pub trait TextClipboardBackend: Send + Sync {
    fn has_text(&self) -> bool;
    fn write_text(&self, text: &str) -> Result<(), TextClipboardError>;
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

/// Result of dispatching a standard Edit menu or context-menu command.
pub enum TextClipboardCommandResult {
    Applied,
    NoChange,
    /// Paste was requested; receive the result on a worker and apply it later.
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

    /// Copy the selected text without changing the selection.
    pub fn copy(&self, buffer: &TextBuffer) -> Result<bool, TextClipboardError> {
        let Some(text) = buffer.copy_selection() else {
            return Ok(false);
        };
        self.clipboard.write_text(&text)?;
        Ok(true)
    }

    /// Cut only after the host has successfully published the selected text.
    pub fn cut(&self, buffer: &mut TextBuffer) -> Result<bool, TextClipboardError> {
        let original = buffer.clone();
        let Some(text) = original.copy_selection() else {
            return Ok(false);
        };
        self.clipboard.write_text(&text)?;
        if *buffer != original {
            return Ok(false);
        }
        let _ = buffer.cut_selection();
        Ok(true)
    }

    /// Whether the current native Wayland offer contains supported text.
    pub fn can_paste_text(&self) -> bool {
        self.clipboard.has_text()
    }

    /// Request paste asynchronously; cancellation is owned by the editor.
    pub fn request_paste(
        &self,
        cancellation: Arc<AtomicBool>,
    ) -> Result<TextPasteReceiver, TextClipboardError> {
        self.clipboard.request_text_paste(cancellation)
    }

    /// Replace the current selection with text collected by the host.
    pub fn apply_paste(buffer: &mut TextBuffer, text: &str) {
        buffer.paste_text(text);
    }

    /// Execute a shared Edit command against the focused text control.
    pub fn execute(
        &self,
        command: aurea_desktop_api::menus::MenuCommand,
        buffer: &mut TextBuffer,
        cancellation: Arc<AtomicBool>,
    ) -> Result<TextClipboardCommandResult, TextClipboardError> {
        use aurea_desktop_api::menus::MenuCommand;
        match command {
            MenuCommand::Undo => Ok(if buffer.undo() {
                TextClipboardCommandResult::Applied
            } else {
                TextClipboardCommandResult::NoChange
            }),
            MenuCommand::Redo => Ok(if buffer.redo() {
                TextClipboardCommandResult::Applied
            } else {
                TextClipboardCommandResult::NoChange
            }),
            MenuCommand::Copy => Ok(if self.copy(buffer)? {
                TextClipboardCommandResult::Applied
            } else {
                TextClipboardCommandResult::NoChange
            }),
            MenuCommand::Cut => Ok(if self.cut(buffer)? {
                TextClipboardCommandResult::Applied
            } else {
                TextClipboardCommandResult::NoChange
            }),
            MenuCommand::Paste => self
                .request_paste(cancellation)
                .map(TextClipboardCommandResult::Paste),
            MenuCommand::SelectAll => {
                if buffer.text().is_empty() {
                    Ok(TextClipboardCommandResult::NoChange)
                } else {
                    buffer.select_all();
                    Ok(TextClipboardCommandResult::Applied)
                }
            }
            MenuCommand::DeleteSelection => Ok(if buffer.delete_selection() {
                TextClipboardCommandResult::Applied
            } else {
                TextClipboardCommandResult::NoChange
            }),
            _ => Ok(TextClipboardCommandResult::Unsupported),
        }
    }
}
