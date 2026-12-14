// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Focused ClipboardService implementation.

use super::super::*;

impl ClipboardService {
    pub fn configure_history(
        &self,
        policy: ClipboardHistoryPolicy,
        store: Arc<dyn ClipboardHistoryStore>,
    ) -> Result<(), ClipboardError> {
        let engine = ClipboardHistoryEngine::new(policy, store)?;
        *self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(engine);
        Ok(())
    }

    /// Updates history preferences without changing the current selection.
    pub fn set_history_policy(&self, policy: ClipboardHistoryPolicy) -> Result<(), ClipboardError> {
        let history = self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let engine = history
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        engine.set_policy(policy)
    }

    /// Returns bounded history metadata through the trusted service boundary.
    /// The application IPC adapter must authorize callers before reaching here.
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

    /// Reads one retained representation. Callers must pass through the
    /// application permission broker; the store is never exposed to clients.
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

    /// Clears retained history without clearing the active clipboard selection.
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
    pub(super) fn enqueue_history_capture(
        &self,
        source: Arc<dyn ClipboardWriteSource>,
        mime_types: Vec<ClipboardMimeType>,
        classification: aurea_desktop_api::clipboard::ClipboardContentClassification,
    ) {
        let history = self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(engine) = history.as_ref() {
            // Capture is best-effort and bounded. A queue/storage failure must
            // never turn a successful clipboard write into a failed write.
            let _ = engine.capture(source, mime_types, classification);
        }
    }
}
