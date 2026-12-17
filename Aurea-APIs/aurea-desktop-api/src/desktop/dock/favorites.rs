// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded, immutable favorite identities shared by the Shell and compositor.

use std::sync::{Arc, RwLock};

/// The Dock favorite well has exactly five stable positions.
pub const DOCK_FAVORITE_SLOT_COUNT: usize = 5;

/// Immutable favorite identities captured for one render frame.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DockFavoritesSnapshot {
    pub entries: [Option<String>; DOCK_FAVORITE_SLOT_COUNT],
}

impl DockFavoritesSnapshot {
    /// Returns the number of populated favorite slots.
    pub fn len(&self) -> usize {
        self.entries.iter().filter(|entry| entry.is_some()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.iter().all(Option::is_none)
    }
}

#[derive(Clone, Debug, Default)]
pub struct DockFavoritesController {
    state: Arc<RwLock<(u64, DockFavoritesSnapshot)>>,
}

impl DockFavoritesController {
    pub fn new() -> Self {
        Self::default()
    }

    /// Publishes at most five valid, unique desktop-entry IDs in slot order.
    /// Invalid entries are ignored; unused positions remain empty.
    pub fn publish(&self, desktop_entry_ids: impl IntoIterator<Item = String>) -> bool {
        let mut entries: [Option<String>; DOCK_FAVORITE_SLOT_COUNT] =
            std::array::from_fn(|_| None);
        let mut next = 0;
        for id in desktop_entry_ids {
            if next == DOCK_FAVORITE_SLOT_COUNT {
                break;
            }
            if !Self::valid_desktop_entry_id(&id)
                || entries.iter().flatten().any(|existing| existing == &id)
            {
                continue;
            }
            entries[next] = Some(id);
            next += 1;
        }
        let snapshot = DockFavoritesSnapshot { entries };
        let mut state = self.state.write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.1 == snapshot {
            return false;
        }
        state.0 = state.0.wrapping_add(1);
        state.1 = snapshot;
        true
    }

    /// Returns the latest immutable favorite snapshot and its revision.
    pub fn snapshot(&self) -> (u64, DockFavoritesSnapshot) {
        let state = self.state.read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (state.0, state.1.clone())
    }

    fn valid_desktop_entry_id(id: &str) -> bool {
        !id.is_empty()
            && id.len() <= 255
            && id.ends_with(".desktop")
            && id.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_')
            })
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/desktop/dock_favorites_tests.rs"]
mod tests;
