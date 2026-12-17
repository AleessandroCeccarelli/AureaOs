// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared Clipboard actions for native AureaOS text controls.
//!
//! The control owns editing semantics; the system Clipboard owns transport,
//! permissions and history. Paste streams are returned to the caller so the
//! application can collect them on a worker rather than blocking its UI loop.

use std::sync::Arc;

use aurea_desktop_api::clipboard::{
    ApplicationClipboard, ApplicationClipboardTextExt, ClipboardContentClassification,
    ClipboardError, ClipboardReadStream,
};

use super::TextBuffer;

/// Failure while applying a text-control Clipboard action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextClipboardError {
    NoSelection,
    Clipboard(ClipboardError),
}

impl From<ClipboardError> for TextClipboardError {
    fn from(error: ClipboardError) -> Self {
        Self::Clipboard(error)
    }
}

/// Clipboard capability bound to one native text control.
pub struct TextClipboardActions {
    clipboard: Arc<dyn ApplicationClipboard>,
}

impl TextClipboardActions {
    pub fn new(clipboard: Arc<dyn ApplicationClipboard>) -> Self {
        Self { clipboard }
    }

    /// Copy the selected text. The selection remains unchanged.
    ///
    /// Generic text controls cannot determine whether selected text contains
    /// private data, so they classify it as Sensitive. A trusted application
    /// may opt into General only when its own data model can establish that.
    pub fn copy(&self, buffer: &TextBuffer) -> Result<bool, TextClipboardError> {
        let Some(text) = buffer.copy_selection() else {
            return Ok(false);
        };
        self.clipboard
            .write_text(&text, ClipboardContentClassification::Sensitive)?;
        Ok(true)
    }

    /// Cut only after the system Clipboard has accepted the copied payload.
    ///
    /// If authorization or transport setup fails, the user's selected text
    /// remains in the editor; there is no destructive partial cut.
    pub fn cut(&self, buffer: &mut TextBuffer) -> Result<bool, TextClipboardError> {
        let original_buffer = buffer.clone();
        let Some(text) = original_buffer.copy_selection() else {
            return Ok(false);
        };
        self.clipboard
            .write_text(&text, ClipboardContentClassification::Sensitive)?;

        // Publishing the payload may cross an application/provider boundary.
        // Never delete a selection that changed after the cut was requested.
        if *buffer != original_buffer {
            return Ok(false);
        }

        let _ = buffer.cut_selection();
        Ok(true)
    }

    /// Whether the active system offer contains a supported UTF-8 text representation.
    ///
    /// This reads metadata only; payload bytes remain unavailable until Paste is
    /// explicitly invoked and authorized by the Clipboard service.
    pub fn can_paste_text(&self) -> bool {
        let Ok(Some(offer)) = self.clipboard.current() else {
            return false;
        };

        offer
            .mime_types()
            .iter()
            .any(|mime| mime.is_supported_utf8_text())
    }

    /// Begin paste without blocking. Collect the returned stream on a worker,
    /// then pass the resulting UTF-8 string to TextBuffer::paste_text.
    pub fn request_paste(&self) -> Result<ClipboardReadStream, TextClipboardError> {
        self.clipboard.request_text_paste().map_err(Into::into)
    }

    /// Replace the current selection with text already collected from a worker.
    pub fn apply_paste(buffer: &mut TextBuffer, text: &str) {
        buffer.paste_text(text);
    }
}

/// Result of dispatching a standard Edit menu or context-menu command.
pub enum TextClipboardCommandResult {
    Applied,
    NoChange,
    /// Paste was requested; collect this stream on a worker and apply it later.
    Paste(ClipboardReadStream),
    Unsupported,
}

impl TextClipboardActions {
    /// Execute shared text-editing commands for the currently focused control.
    /// The compositor must never invoke these operations against application-owned text.
    pub fn execute(
        &self,
        command: aurea_desktop_api::menus::MenuCommand,
        buffer: &mut TextBuffer,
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
            MenuCommand::Paste => self.request_paste().map(TextClipboardCommandResult::Paste),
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
