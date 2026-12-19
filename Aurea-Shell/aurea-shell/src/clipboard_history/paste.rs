// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Resolves a history entry to text and republishes it as the live selection.

use std::sync::Arc;

use aurea_desktop_api::clipboard::{
    CLIPBOARD_TEXT_MIME_TYPES, ClipboardContentClassification, ClipboardError,
    ClipboardHistoryEntryId, ClipboardMimeType, ClipboardProvider, ClipboardTextSource,
    ClipboardWriteOffer,
};

use super::ClipboardHistorySession;

/// Reads the full retained text of one entry.
pub fn entry_text(
    session: &ClipboardHistorySession,
    id: ClipboardHistoryEntryId,
) -> Result<String, ClipboardError> {
    for candidate in CLIPBOARD_TEXT_MIME_TYPES {
        let mime = ClipboardMimeType::new(candidate)?;
        if let Ok(bytes) = session.service().read_history(id, &mime) {
            return String::from_utf8(bytes).map_err(|_| ClipboardError::InvalidMimeType);
        }
    }
    Err(ClipboardError::ProviderUnavailable)
}

/// Makes `text` the live selection so Ctrl+V works in every Wayland client.
pub fn publish_as_selection(
    session: &ClipboardHistorySession,
    text: &str,
) -> Result<(), ClipboardError> {
    let source = Arc::new(ClipboardTextSource::new(text)?);
    let mime_types = CLIPBOARD_TEXT_MIME_TYPES
        .iter()
        .map(|value| ClipboardMimeType::new(*value))
        .collect::<Result<Vec<_>, _>>()?;
    let offer =
        ClipboardWriteOffer::new_classified(mime_types, ClipboardContentClassification::General)?;
    session.service().write(offer, source).map(|_| ())
}
