// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Manager that applies the history choice to the session Clipboard.

use std::sync::{Arc, Mutex};

use aurea_clipboard::{ClipboardHistoryEngine, ClipboardService, VolatileClipboardHistoryStore};
use aurea_desktop_api::clipboard::{ClipboardError, ClipboardHistoryPolicy};

use super::{ClipboardHistoryPreferences, ClipboardHistoryPreferencesStore};

fn policy_for(preferences: ClipboardHistoryPreferences) -> ClipboardHistoryPolicy {
    ClipboardHistoryPolicy {
        enabled: preferences.enabled,
        // Retained text stays in memory; nothing is written to disk.
        persist_across_restarts: false,
        ..ClipboardHistoryPolicy::default()
    }
}

/// Owns the history preference and keeps the service in step with it.
pub struct ClipboardHistorySession {
    service: Arc<ClipboardService>,
    store: ClipboardHistoryPreferencesStore,
    current: Mutex<ClipboardHistoryPreferences>,
}

impl ClipboardHistorySession {
    /// Builds the in-memory engine from the saved choice and attaches it.
    pub fn start(
        service: Arc<ClipboardService>,
        store: ClipboardHistoryPreferencesStore,
    ) -> Result<Self, ClipboardError> {
        let preferences = store.load();
        let engine = ClipboardHistoryEngine::new(
            policy_for(preferences),
            Arc::new(VolatileClipboardHistoryStore::new()),
        )?;
        service.attach_history_engine(engine)?;
        Ok(Self {
            service,
            store,
            current: Mutex::new(preferences),
        })
    }

    /// The session Clipboard this history belongs to.
    pub fn service(&self) -> &Arc<ClipboardService> {
        &self.service
    }

    /// Forgets every retained entry; the live selection is untouched.
    pub fn clear(&self) -> Result<(), String> {
        self.service
            .clear_history()
            .map_err(|error| format!("{error:?}"))
    }

    /// Forgets every entry except the pinned ones (the flyout's "Clear").
    pub fn clear_unpinned(&self) -> Result<(), String> {
        self.service
            .clear_history_unpinned()
            .map_err(|error| format!("{error:?}"))
    }

    /// Pins the entry, or unpins it when it is already pinned.
    pub fn toggle_pin(
        &self,
        entry: aurea_desktop_api::clipboard::ClipboardHistoryEntryId,
    ) -> Result<(), String> {
        let pinned = self.service.is_history_pinned(entry);
        self.service
            .set_history_pinned(entry, !pinned)
            .map_err(|error| format!("{error:?}"))
    }

    /// Forgets one retained entry.
    pub fn forget(
        &self,
        entry: aurea_desktop_api::clipboard::ClipboardHistoryEntryId,
    ) -> Result<(), String> {
        self.service
            .delete_history_entry(entry)
            .map_err(|error| format!("{error:?}"))
    }

    pub fn enabled(&self) -> bool {
        self.current
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .enabled
    }

    /// Turns history on or off. Turning it off also forgets what was kept.
    pub fn set_enabled(&self, enabled: bool) -> Result<(), String> {
        let preferences = ClipboardHistoryPreferences { enabled };
        self.service
            .set_history_policy(policy_for(preferences))
            .map_err(|error| format!("{error:?}"))?;
        if !enabled {
            self.service
                .clear_history()
                .map_err(|error| format!("{error:?}"))?;
        }
        self.store
            .save(preferences)
            .map_err(|error| error.to_string())?;
        *self
            .current
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = preferences;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/clipboard_history_session_tests.rs"]
mod tests;
