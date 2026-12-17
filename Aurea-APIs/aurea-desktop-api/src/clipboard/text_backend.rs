// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent asynchronous text Clipboard host contract.

use std::{
    sync::{Arc, atomic::AtomicBool, mpsc::Receiver},
};

/// Failure reported by an application host's native text Clipboard adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextClipboardError {
    Unavailable,
    TransferFailed,
}

/// Completion channel for publishing a text selection.
pub type TextPublishReceiver = Receiver<Result<(), TextClipboardError>>;
/// Completion channel for receiving a text selection.
pub type TextPasteReceiver = Receiver<Result<String, TextClipboardError>>;

/// Narrow asynchronous interface consumed by shared text controls.
///
/// Implementations enqueue work on the application's native clipboard event
/// loop. They must not block the caller or own editor selection semantics.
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
