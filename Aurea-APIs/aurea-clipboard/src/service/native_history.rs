// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! History for selections that travel on the standard Wayland path.
//!
//! Applications copy through `wl_data_device`, so their data never enters the
//! service. The compositor, as owner of the session Clipboard, may hand the
//! text of such a selection here; it becomes a retained history copy only and
//! never replaces or republishes the live selection.

use super::super::*;
use aurea_desktop_api::clipboard::{
    CLIPBOARD_TEXT_MIME_TYPES, ClipboardContentClassification, ClipboardHistoryPolicy,
    ClipboardTextSource, selection_is_sensitive,
};

impl ClipboardService {
    /// Whether history would keep a captured selection right now.
    pub fn history_capture_enabled(&self) -> bool {
        self.history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .is_some_and(ClipboardHistoryEngine::is_enabled)
    }

    /// Applies the user's history policy to the attached engine.
    pub fn set_history_policy(&self, policy: ClipboardHistoryPolicy) -> Result<(), ClipboardError> {
        self.history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?
            .set_policy(policy)
    }

    /// Queues the text of a native selection as a history copy.
    pub fn record_native_text(&self, text: &str) -> Result<(), ClipboardError> {
        let source = Arc::new(ClipboardTextSource::new(text)?);
        let mime_types = CLIPBOARD_TEXT_MIME_TYPES
            .iter()
            .map(|value| ClipboardMimeType::new(*value))
            .collect::<Result<Vec<_>, _>>()?;
        self.enqueue_history_capture(source, mime_types, ClipboardContentClassification::General);
        Ok(())
    }

    /// Queues a selection that applications copied through Wayland.
    ///
    /// `source` must be an immutable lease of the data (its owner may be gone
    /// by the time history reads it) and `offered` every type the owner
    /// advertised. A selection marked sensitive, for instance by a password
    /// manager, is dropped here and never read.
    pub fn record_native_selection(
        &self,
        source: Arc<dyn ClipboardWriteSource>,
        offered: &[ClipboardMimeType],
    ) -> Result<(), ClipboardError> {
        if selection_is_sensitive(offered.iter().map(ClipboardMimeType::as_str)) {
            return Ok(());
        }
        let wanted = crate::history_capture_mime_types(offered);
        if wanted.is_empty() {
            return Ok(());
        }
        self.enqueue_history_capture(source, wanted, ClipboardContentClassification::General);
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/native_history_tests.rs"]
mod tests;
