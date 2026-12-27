// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! What the user curates in the history: pinned entries, entries shared with
//! the assistant, and search.
//!
//! Marks live in memory for the desktop session and never reach the storage
//! format or the IPC wire. Pinned entries survive expiry, the entry limit and
//! "Clear"; turning history off or clearing everything forgets them too.
//!
//! Privacy: nothing is visible to the assistant by default. The user shares
//! single entries explicitly, and only those can be listed for it. The caller
//! (the IPC broker) still has to authorize the assistant's capability.

use std::collections::BTreeSet;
use std::sync::Mutex;

use aurea_desktop_api::clipboard::{
    ClipboardError, ClipboardHistoryEntry, ClipboardHistoryEntryId, ClipboardHistoryQuery,
};

use super::capture::ClipboardHistoryEngine;
use super::policy::MAX_HISTORY_ENTRIES;

/// Most entries that can be pinned at once.
pub const MAX_PINNED_ENTRIES: usize = 25;
/// Page size used while scanning the history.
const SCAN_PAGE: u16 = 100;

#[derive(Default)]
pub(super) struct Curation {
    pinned: Mutex<BTreeSet<u64>>,
    shared: Mutex<BTreeSet<u64>>,
}

impl Curation {
    pub(super) fn pinned_ids(&self) -> BTreeSet<u64> {
        lock(&self.pinned).clone()
    }

    pub(super) fn forget(&self, id: u64) {
        lock(&self.pinned).remove(&id);
        lock(&self.shared).remove(&id);
    }

    pub(super) fn forget_all(&self) {
        lock(&self.pinned).clear();
        lock(&self.shared).clear();
    }

    /// After "clear unpinned": only pinned marks stay meaningful.
    pub(super) fn retain_pinned(&self) {
        let pinned = lock(&self.pinned).clone();
        lock(&self.shared).retain(|id| pinned.contains(id));
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl ClipboardHistoryEngine {
    /// Every retained entry, newest first, as far as the hard entry bound.
    fn scan(&self) -> Result<Vec<ClipboardHistoryEntry>, ClipboardError> {
        let mut all = Vec::new();
        let mut before = None;
        while all.len() < usize::from(MAX_HISTORY_ENTRIES) {
            let page = self.list(ClipboardHistoryQuery {
                before,
                limit: SCAN_PAGE,
            })?;
            let Some(last) = page.last() else { break };
            before = Some(last.id);
            let short = page.len() < usize::from(SCAN_PAGE);
            all.extend(page);
            if short {
                break;
            }
        }
        Ok(all)
    }

    fn require_retained(&self, id: ClipboardHistoryEntryId) -> Result<(), ClipboardError> {
        self.scan()?
            .iter()
            .any(|entry| entry.id == id)
            .then_some(())
            .ok_or(ClipboardError::ProviderUnavailable)
    }

    /// Pins or unpins a retained entry. At most [`MAX_PINNED_ENTRIES`].
    pub fn set_pinned(
        &self,
        id: ClipboardHistoryEntryId,
        pinned: bool,
    ) -> Result<(), ClipboardError> {
        if !pinned {
            lock(&self.curation.pinned).remove(&id.value());
            return Ok(());
        }
        self.require_retained(id)?;
        let mut set = lock(&self.curation.pinned);
        if !set.contains(&id.value()) && set.len() >= MAX_PINNED_ENTRIES {
            return Err(ClipboardError::TooManyTransfers);
        }
        set.insert(id.value());
        Ok(())
    }

    pub fn is_pinned(&self, id: ClipboardHistoryEntryId) -> bool {
        lock(&self.curation.pinned).contains(&id.value())
    }

    /// Shares one retained entry with the assistant, or takes it back.
    pub fn set_shared_with_assistant(
        &self,
        id: ClipboardHistoryEntryId,
        shared: bool,
    ) -> Result<(), ClipboardError> {
        if !shared {
            lock(&self.curation.shared).remove(&id.value());
            return Ok(());
        }
        self.require_retained(id)?;
        lock(&self.curation.shared).insert(id.value());
        Ok(())
    }

    pub fn is_shared_with_assistant(&self, id: ClipboardHistoryEntryId) -> bool {
        lock(&self.curation.shared).contains(&id.value())
    }

    /// The only entries the assistant may see: those the user shared.
    pub fn assistant_entries(&self) -> Result<Vec<ClipboardHistoryEntry>, ClipboardError> {
        let shared = lock(&self.curation.shared).clone();
        Ok(self
            .scan()?
            .into_iter()
            .filter(|entry| shared.contains(&entry.id.value()))
            .collect())
    }

    /// Entries whose text preview contains `query` (case-insensitive), pinned
    /// first and newest first within each group. An empty query lists all.
    pub fn search(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<ClipboardHistoryEntry>, ClipboardError> {
        let needle = query.trim().to_lowercase();
        let pinned = self.curation.pinned_ids();
        let (mut first, mut rest): (Vec<_>, Vec<_>) = self
            .scan()?
            .into_iter()
            .filter(|entry| {
                needle.is_empty()
                    || entry
                        .text_preview
                        .as_deref()
                        .is_some_and(|text| text.to_lowercase().contains(&needle))
            })
            .partition(|entry| pinned.contains(&entry.id.value()));
        first.append(&mut rest);
        first.truncate(limit);
        Ok(first)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/history_curation_tests.rs"]
mod tests;
