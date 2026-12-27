// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Explicit, bounded session-only history store.
//!
//! This is not a fallback for failed durable storage. The engine selects it
//! only when the user has chosen not to persist history across restarts.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{
    Mutex,
    atomic::{AtomicU64, Ordering},
};

use aurea_desktop_api::clipboard::{
    ClipboardError, ClipboardHistoryEntry, ClipboardHistoryEntryId, ClipboardHistoryQuery,
    ClipboardMimeType,
};

use super::store::{
    ClipboardHistoryStore, HistoryPersistenceMode, HistoryRecovery, HistoryRepresentation,
    NewHistoryEntry,
};

const MAX_SESSION_ENTRIES: usize = 500;
const MAX_SESSION_BYTES: u64 = 512 * 1024 * 1024;

struct VolatileEntry {
    metadata: ClipboardHistoryEntry,
    representations: Vec<HistoryRepresentation>,
}

#[derive(Default)]
struct VolatileState {
    entries: BTreeMap<u64, VolatileEntry>,
    retained_bytes: u64,
}

/// In-memory history that exists only for the lifetime of the desktop session.
/// Both item count and aggregate payload bytes are hard bounded.
pub struct VolatileClipboardHistoryStore {
    state: Mutex<VolatileState>,
    next_id: AtomicU64,
}

impl Default for VolatileClipboardHistoryStore {
    fn default() -> Self {
        Self::new()
    }
}

impl VolatileClipboardHistoryStore {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(VolatileState::default()),
            next_id: AtomicU64::new(1),
        }
    }

    fn remove_oldest(state: &mut VolatileState, protected: &BTreeSet<u64>) -> bool {
        if let Some(id) = state
            .entries
            .keys()
            .find(|id| !protected.contains(id))
            .copied()
            && let Some(entry) = state.entries.remove(&id)
        {
            state.retained_bytes = state
                .retained_bytes
                .saturating_sub(entry.metadata.content_bytes);
            return true;
        }
        false
    }
}

impl ClipboardHistoryStore for VolatileClipboardHistoryStore {
    fn persistence_mode(&self) -> HistoryPersistenceMode {
        HistoryPersistenceMode::SessionOnly
    }

    fn recover(&self) -> Result<HistoryRecovery, ClipboardError> {
        Ok(HistoryRecovery::default())
    }

    fn insert(&self, entry: NewHistoryEntry) -> Result<ClipboardHistoryEntryId, ClipboardError> {
        if entry.representations.is_empty()
            || entry.representations.len() > super::super::MAX_HISTORY_REPRESENTATIONS
        {
            return Err(ClipboardError::InvalidOffer);
        }
        let content_bytes = entry
            .representations
            .iter()
            .try_fold(0_u64, |total, item| {
                total
                    .checked_add(item.payload.len() as u64)
                    .filter(|value| *value <= MAX_SESSION_BYTES)
                    .ok_or(ClipboardError::TransferTooLarge)
            })?;
        if content_bytes == 0 {
            return Err(ClipboardError::InvalidOffer);
        }

        let id = self
            .next_id
            .try_update(Ordering::AcqRel, Ordering::Acquire, |current| {
                current.checked_add(1)
            })
            .map_err(|_| ClipboardError::TransportFailure)?;
        let metadata = ClipboardHistoryEntry {
            id: ClipboardHistoryEntryId::from_service(id),
            created_at_unix_millis: entry.created_at_unix_millis,
            mime_types: entry
                .representations
                .iter()
                .map(|representation| representation.mime_type.clone())
                .collect(),
            content_bytes,
            text_preview: entry.text_preview,
        };

        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while state.entries.len() >= MAX_SESSION_ENTRIES
            || state.retained_bytes.saturating_add(content_bytes) > MAX_SESSION_BYTES
        {
            // Pinned entries are the engine's to protect; an insert only
            // evicts what is unprotected here, and the engine trims first.
            if !Self::remove_oldest(&mut state, &BTreeSet::new()) {
                return Err(ClipboardError::TransferTooLarge);
            }
        }
        state.retained_bytes = state.retained_bytes.saturating_add(content_bytes);
        state.entries.insert(
            id,
            VolatileEntry {
                metadata,
                representations: entry.representations,
            },
        );
        Ok(ClipboardHistoryEntryId::from_service(id))
    }

    fn list(
        &self,
        query: ClipboardHistoryQuery,
    ) -> Result<Vec<ClipboardHistoryEntry>, ClipboardError> {
        let state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(state
            .entries
            .iter()
            .rev()
            .filter(|(id, _)| query.before.is_none_or(|before| **id < before.value()))
            .take(usize::from(query.limit.clamp(1, 100)))
            .map(|(_, entry)| entry.metadata.clone())
            .collect())
    }

    fn read(
        &self,
        entry: ClipboardHistoryEntryId,
        mime_type: &ClipboardMimeType,
        maximum_bytes: u64,
    ) -> Result<Vec<u8>, ClipboardError> {
        let state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let item = state
            .entries
            .get(&entry.value())
            .ok_or(ClipboardError::ProviderUnavailable)?;
        let representation = item
            .representations
            .iter()
            .find(|representation| &representation.mime_type == mime_type)
            .ok_or(ClipboardError::UnsupportedMimeType)?;
        if representation.payload.len() as u64 > maximum_bytes {
            return Err(ClipboardError::TransferTooLarge);
        }
        Ok(representation.payload.clone())
    }

    fn delete_expired(
        &self,
        cutoff_unix_millis: u64,
        protected: &BTreeSet<u64>,
    ) -> Result<u64, ClipboardError> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let expired = state
            .entries
            .iter()
            .filter(|(id, entry)| {
                entry.metadata.created_at_unix_millis < cutoff_unix_millis
                    && !protected.contains(id)
            })
            .map(|(id, _)| *id)
            .collect::<Vec<_>>();
        let count = expired.len() as u64;
        for id in expired {
            if let Some(entry) = state.entries.remove(&id) {
                state.retained_bytes = state
                    .retained_bytes
                    .saturating_sub(entry.metadata.content_bytes);
            }
        }
        Ok(count)
    }

    fn enforce_entry_limit(
        &self,
        maximum_entries: u16,
        protected: &BTreeSet<u64>,
    ) -> Result<u64, ClipboardError> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut removed = 0_u64;
        while state
            .entries
            .keys()
            .filter(|id| !protected.contains(id))
            .count()
            > usize::from(maximum_entries)
        {
            if !Self::remove_oldest(&mut state, protected) {
                break;
            }
            removed = removed.saturating_add(1);
        }
        Ok(removed)
    }

    fn delete(&self, entry: ClipboardHistoryEntryId) -> Result<(), ClipboardError> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let removed = state
            .entries
            .remove(&entry.value())
            .ok_or(ClipboardError::ProviderUnavailable)?;
        state.retained_bytes = state
            .retained_bytes
            .saturating_sub(removed.metadata.content_bytes);
        Ok(())
    }

    fn clear(&self) -> Result<(), ClipboardError> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.entries.clear();
        state.retained_bytes = 0;
        Ok(())
    }

    fn clear_except(&self, protected: &BTreeSet<u64>) -> Result<(), ClipboardError> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.entries.retain(|id, _| protected.contains(id));
        state.retained_bytes = state
            .entries
            .values()
            .map(|entry| entry.metadata.content_bytes)
            .sum();
        Ok(())
    }
}
