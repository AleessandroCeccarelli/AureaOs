// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared, technology-independent clipboard contracts.
//!
//! The session Clipboard provider owns provider-managed offers, grants and
//! transfer lifecycle. legacy compositor backend owns server-side Wayland protocol routing;
//! each application host owns the lifetime of its client-side data sources.
//! Applications exchange MIME-typed data through bounded streams; large
//! transfers must run off the UI event loop and must never be silently truncated.

mod errors;
mod limits;
mod provider;
mod sensitive;
mod text;
mod text_backend;
mod transfer;
mod types;

pub use errors::ClipboardError;
pub use limits::{
    CLIPBOARD_TRANSFER_IDLE_TIMEOUT, CLIPBOARD_TRANSFER_QUEUE_CHUNKS, MAX_CLIPBOARD_CHUNK_BYTES,
    MAX_CLIPBOARD_MIME_TYPE_BYTES, MAX_CLIPBOARD_MIME_TYPES, MAX_CLIPBOARD_TRANSFER_BYTES,
};
pub use provider::{ClipboardProvider, ClipboardWriteOffer, ClipboardWriteSource};
pub use text::{
    ApplicationClipboardTextExt, CLIPBOARD_TEXT_MIME_TYPES, ClipboardTextSource,
    collect_text_paste, collect_text_paste_cancellable, collect_text_paste_with_limits,
    collect_text_paste_with_timeout,
};
pub use transfer::{
    ClipboardReadStream, ClipboardTransferEvent, ClipboardTransferSender, clipboard_read_stream,
};
pub use types::*;

pub use sensitive::selection_is_sensitive;
pub use text_backend::{
    TextClipboardBackend, TextClipboardError, TextPasteReceiver, TextPublishReceiver,
};
