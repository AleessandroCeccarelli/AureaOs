// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-independent text editing state shared by first-party applications.
//! Clipboard transport is supplied by the owning application; this module
//! owns text, cursor and selection semantics only.

mod buffer;
mod clipboard;
mod editor;
mod selection;

pub use buffer::TextBuffer;
pub use clipboard::{
    TextClipboardActions, TextClipboardBackend, TextClipboardCommandResult, TextClipboardError,
    TextPasteReceiver, TextPublishReceiver,
};
pub use editor::{
    PendingTextPaste, PendingTextPublish, TextEditor, TextEditorCommandResult, TextPastePollResult,
};
pub use selection::TextSelection;
