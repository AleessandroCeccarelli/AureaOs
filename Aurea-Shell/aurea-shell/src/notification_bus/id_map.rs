// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Numeric freedesktop notification ids <-> opaque AureaOS ids.
//!
//! The freedesktop protocol identifies a notification with a non-zero `u32`.
//! The service assigns them, remembers which producer owns each one (so only
//! the producer can replace or close it) and forgets the oldest entries once a
//! bounded table is full.

use std::collections::{BTreeMap, HashMap};

use aurea_desktop_api::notifications::NotificationId;

const MAX_TRACKED: usize = 1024;

#[derive(Debug, Default)]
pub struct IdMap {
    next: u32,
    entries: BTreeMap<u32, Entry>,
    by_id: HashMap<String, u32>,
}

#[derive(Debug, Clone)]
struct Entry {
    id: NotificationId,
    owner: String,
}

impl IdMap {
    /// Registers `id` for `owner` and returns its numeric id.
    pub fn assign(&mut self, id: NotificationId, owner: &str) -> u32 {
        while self.entries.len() >= MAX_TRACKED {
            let Some((&oldest, _)) = self.entries.iter().next() else {
                break;
            };
            self.forget(oldest);
        }
        let numeric = self.allocate();
        self.by_id.insert(id.as_str().to_owned(), numeric);
        self.entries.insert(
            numeric,
            Entry {
                id,
                owner: owner.to_owned(),
            },
        );
        numeric
    }

    /// Re-registers `id` under an existing numeric id (the `replaces_id` rule:
    /// a replacing notification keeps its number).
    pub fn rebind(&mut self, numeric: u32, id: NotificationId, owner: &str) {
        self.forget(numeric);
        self.by_id.insert(id.as_str().to_owned(), numeric);
        self.entries.insert(
            numeric,
            Entry {
                id,
                owner: owner.to_owned(),
            },
        );
    }

    fn allocate(&mut self) -> u32 {
        loop {
            // 0 is reserved by the protocol ("no notification").
            self.next = self.next.checked_add(1).unwrap_or(1);
            if !self.entries.contains_key(&self.next) {
                return self.next;
            }
        }
    }

    /// The AureaOS id for `numeric`, only when `owner` produced it.
    pub fn resolve_owned(&self, numeric: u32, owner: &str) -> Option<NotificationId> {
        self.entries
            .get(&numeric)
            .filter(|entry| entry.owner == owner)
            .map(|entry| entry.id.clone())
    }

    /// The numeric id of a notification, for lifecycle signals.
    pub fn numeric(&self, id: &NotificationId) -> Option<u32> {
        self.by_id.get(id.as_str()).copied()
    }

    /// Forgets a numeric id.
    pub fn forget(&mut self, numeric: u32) {
        if let Some(entry) = self.entries.remove(&numeric) {
            self.by_id.remove(entry.id.as_str());
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/notification_id_map_tests.rs"]
mod tests;
