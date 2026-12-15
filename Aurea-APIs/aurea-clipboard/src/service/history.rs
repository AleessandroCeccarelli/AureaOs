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


    /// Restores one retained representation as the active clipboard selection.
    ///
    /// The restored offer is Ephemeral so it is never captured as a second
    /// history entry. The history record itself remains unchanged.
    pub fn restore_history(
        &self,
        entry: ClipboardHistoryEntryId,
        mime_type: &ClipboardMimeType,
    ) -> Result<ClipboardOfferId, ClipboardError> {
        let payload = self.read_history(entry, mime_type)?;
        let offer = ClipboardWriteOffer::new_classified(
            vec![mime_type.clone()],
            aurea_desktop_api::clipboard::ClipboardContentClassification::Ephemeral,
        )?;
        aurea_desktop_api::clipboard::ClipboardProvider::write(
            self,
            offer,
            Arc::new(RetainedClipboardPayload(payload)),
        )
    }

    /// Immutable payload source used only while publishing a restored entry.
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


/// Immutable bounded payload source for a restored history representation.
struct RetainedClipboardPayload(Vec<u8>);

impl ClipboardWriteSource for RetainedClipboardPayload {
    fn stream(
        &self,
        _mime_type: &ClipboardMimeType,
        sink: aurea_desktop_api::clipboard::ClipboardTransferSender,
    ) -> Result<(), ClipboardError> {
        for chunk in self.0.chunks(aurea_desktop_api::clipboard::MAX_CLIPBOARD_CHUNK_BYTES) {
            sink.send_chunk(chunk.to_vec())?;
        }
        Ok(())
    }
}
