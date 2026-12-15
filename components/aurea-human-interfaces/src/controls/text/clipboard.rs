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
    pub fn copy(&self, buffer: &TextBuffer) -> Result<bool, TextClipboardError> {
        let Some(text) = buffer.copy_selection() else {
            return Ok(false);
        };
        self.clipboard
            .write_text(&text, ClipboardContentClassification::General)?;
        Ok(true)
    }

    /// Cut only after the system Clipboard has accepted the copied payload.
    ///
    /// If authorization or transport setup fails, the user's selected text
    /// remains in the editor; there is no destructive partial cut.
    pub fn cut(&self, buffer: &mut TextBuffer) -> Result<bool, TextClipboardError> {
        let Some(text) = buffer.copy_selection() else {
            return Ok(false);
        };
        self.clipboard
            .write_text(&text, ClipboardContentClassification::General)?;
        let _ = buffer.cut_selection();
        Ok(true)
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
