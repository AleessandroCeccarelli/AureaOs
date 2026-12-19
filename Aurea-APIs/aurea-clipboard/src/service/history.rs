// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session wiring for the independently bounded clipboard history engine.

use super::super::*;
use aurea_desktop_api::clipboard::{
    ClipboardContentClassification, ClipboardHistoryEntry, ClipboardHistoryEntryId,
    ClipboardHistoryQuery,
};

impl ClipboardService {
    /// Attaches the session history engine after its storage recovery succeeds.
    /// Replacing the engine is explicit and never changes the active selection.
    pub fn attach_history_engine(
        &self,
        engine: ClipboardHistoryEngine,
    ) -> Result<(), ClipboardError> {
        let mut history = self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *history = Some(engine);
        Ok(())
    }

    /// Enqueue an independent history lease without delaying live copy/paste.
    pub(super) fn enqueue_history_capture(
        &self,
        source: Arc<dyn ClipboardWriteSource>,
        mime_types: Vec<ClipboardMimeType>,
        classification: ClipboardContentClassification,
    ) {
        let history = self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(engine) = history.as_ref() {
            // Queue saturation or unavailable history must never roll back a
            // selection that has already been published to Wayland clients.
            let _ = engine.capture(source, mime_types, classification);
        }
    }

    /// Lists bounded history metadata; no payload bytes are exposed here.
    pub fn history(
        &self,
        query: ClipboardHistoryQuery,
    ) -> Result<Vec<ClipboardHistoryEntry>, ClipboardError> {
        let history = self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        history
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?
            .list(query)
    }

    /// Reads one retained representation under the engine's configured byte cap.
    pub fn read_history(
        &self,
        entry: ClipboardHistoryEntryId,
        mime_type: &ClipboardMimeType,
    ) -> Result<Vec<u8>, ClipboardError> {
        let history = self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        history
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?
            .read(entry, mime_type)
    }

    /// Removes one history entry; the live Wayland selection is untouched.
    pub fn delete_history_entry(
        &self,
        entry: ClipboardHistoryEntryId,
    ) -> Result<(), ClipboardError> {
        let history = self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        history
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?
            .delete(entry)
    }

    /// Clears retained records only; the live Wayland selection is untouched.
    pub fn clear_history(&self) -> Result<(), ClipboardError> {
        let history = self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        history
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?
            .clear()
    }
}
