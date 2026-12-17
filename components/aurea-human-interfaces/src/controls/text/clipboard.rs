// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Platform adapter contract for text-control Clipboard commands.
//!
//! This module owns text-editing semantics only. The application host supplies
//! an adapter backed by its standard Wayland data-device client; this trait is
//! not a Clipboard service, selection owner, IPC protocol or transfer broker.

use std::sync::{Arc, mpsc::Receiver, atomic::AtomicBool};

use super::TextBuffer;

/// Failure while dispatching or completing a platform Clipboard operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextClipboardError {
    NoSelection,
    Unavailable,
    TransferFailed,
}

/// Receiver for a paste operation initiated by the platform Wayland adapter.
pub type TextPasteReceiver = Receiver<Result<String, TextClipboardError>>;

/// Narrow host adapter for a focused text control.
///
/// Implementations must use the platform's standard Clipboard transport
/// (Wayland data-device on AureaOS). The adapter may be event-loop-affine:
/// Wayland protocol objects must remain on their owning dispatch thread.
/// Paste workers must observe the supplied cancellation flag; the owner of a
/// pending paste is responsible for setting it when the operation is dropped,
/// the control loses focus, or its target buffer is replaced.
pub trait TextClipboardBackend {
    fn has_text(&self) -> bool;
    fn write_text(&self, text: &str) -> Result<(), TextClipboardError>;
    fn request_text_paste(
        &self,
        cancellation: Arc<AtomicBool>,
    ) -> Result<TextPasteReceiver, TextClipboardError>;
}

/// Text editing commands shared by native controls; transport stays host-owned.
pub struct TextClipboardActions {
    backend: Arc<dyn TextClipboardBackend>,
}

impl TextClipboardActions {
    pub fn new(backend: Arc<dyn TextClipboardBackend>) -> Self {
        Self { backend }
    }

    /// Copy the selected text. The selection remains unchanged.
    pub fn copy(&self, buffer: &TextBuffer) -> Result<bool, TextClipboardError> {
        let Some(text) = buffer.copy_selection() else {
            return Ok(false);
        };
        self.backend.write_text(&text)?;
        Ok(true)
    }

    /// Cut only after the platform adapter has accepted the copied payload.
    pub fn cut(&self, buffer: &mut TextBuffer) -> Result<bool, TextClipboardError> {
        let original_buffer = buffer.clone();
        let Some(text) = original_buffer.copy_selection() else {
            return Ok(false);
        };
        self.backend.write_text(&text)?;
        if *buffer != original_buffer {
            return Ok(false);
        }
        let _ = buffer.cut_selection();
        Ok(true)
    }

    pub fn can_paste_text(&self) -> bool {
        self.backend.has_text()
    }

    pub fn request_paste(
        &self,
        cancellation: Arc<AtomicBool>,
    ) -> Result<TextPasteReceiver, TextClipboardError> {
        self.backend.request_text_paste(cancellation)
    }

    pub fn apply_paste(buffer: &mut TextBuffer, text: &str) {
        buffer.paste_text(text);
    }
}

/// Result of dispatching a standard Edit menu or context-menu command.
pub enum TextClipboardCommandResult {
    Applied,
    NoChange,
    Paste(TextPasteReceiver),
    Unsupported,
}

impl TextClipboardActions {
    /// Execute shared text-editing commands for the currently focused control.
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
                buffer.select_all();
                Ok(TextClipboardCommandResult::Applied)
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
