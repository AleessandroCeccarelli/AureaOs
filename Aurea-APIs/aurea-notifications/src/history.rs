// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Notification Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded in-memory history, oldest first.

use std::collections::VecDeque;

use aurea_desktop_api::notifications::NotificationId;

use crate::record::NotificationRecord;

#[derive(Debug)]
pub struct History {
    capacity: usize,
    records: VecDeque<NotificationRecord>,
}

impl History {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            records: VecDeque::new(),
        }
    }

    /// Store a record, dropping the oldest when full.
    pub fn push(&mut self, record: NotificationRecord) {
        if self.records.len() == self.capacity {
            self.records.pop_front();
        }
        self.records.push_back(record);
    }

    pub fn get_mut(&mut self, id: &NotificationId) -> Option<&mut NotificationRecord> {
        self.records.iter_mut().find(|record| &record.id == id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &NotificationRecord> {
        self.records.iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut NotificationRecord> {
        self.records.iter_mut()
    }

    pub fn clear(&mut self) {
        self.records.clear();
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

#[cfg(test)]
#[path = "../tests/unit/history_tests.rs"]
mod tests;
