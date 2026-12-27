// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Service entry points for pinned entries, search and the assistant's view
//! of the history. Authorization belongs to the caller (the Shell for the
//! user's own panel, the IPC broker for applications and the assistant).

use super::super::*;
use aurea_desktop_api::clipboard::{ClipboardHistoryEntry, ClipboardHistoryEntryId};

impl ClipboardService {
    fn with_history<T>(
        &self,
        operation: impl FnOnce(&ClipboardHistoryEngine) -> Result<T, ClipboardError>,
    ) -> Result<T, ClipboardError> {
        let history = self
            .history
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        operation(
            history
                .as_ref()
                .ok_or(ClipboardError::ProviderUnavailable)?,
        )
    }

    /// Pins or unpins one retained entry.
    pub fn set_history_pinned(
        &self,
        entry: ClipboardHistoryEntryId,
        pinned: bool,
    ) -> Result<(), ClipboardError> {
        self.with_history(|engine| engine.set_pinned(entry, pinned))
    }

    /// Whether `entry` is pinned; false when history is unavailable.
    pub fn is_history_pinned(&self, entry: ClipboardHistoryEntryId) -> bool {
        self.with_history(|engine| Ok(engine.is_pinned(entry)))
            .unwrap_or(false)
    }

    /// Clears the history but keeps pinned entries.
    pub fn clear_history_unpinned(&self) -> Result<(), ClipboardError> {
        self.with_history(ClipboardHistoryEngine::clear_unpinned)
    }

    /// Case-insensitive search of text previews, pinned entries first.
    pub fn search_history(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<ClipboardHistoryEntry>, ClipboardError> {
        self.with_history(|engine| engine.search(query, limit))
    }

    /// Shares one entry with the assistant, or takes it back.
    pub fn set_history_shared_with_assistant(
        &self,
        entry: ClipboardHistoryEntryId,
        shared: bool,
    ) -> Result<(), ClipboardError> {
        self.with_history(|engine| engine.set_shared_with_assistant(entry, shared))
    }

    /// Whether the user shared `entry` with the assistant.
    pub fn is_history_shared_with_assistant(&self, entry: ClipboardHistoryEntryId) -> bool {
        self.with_history(|engine| Ok(engine.is_shared_with_assistant(entry)))
            .unwrap_or(false)
    }

    /// The entries the user shared with the assistant, and nothing else.
    pub fn assistant_history(&self) -> Result<Vec<ClipboardHistoryEntry>, ClipboardError> {
        self.with_history(ClipboardHistoryEngine::assistant_entries)
    }
}
