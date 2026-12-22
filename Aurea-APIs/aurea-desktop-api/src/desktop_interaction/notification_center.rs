// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared state of the notification center (the Win+N panel on the right).
//!
//! The Shell owns the notification service and publishes what the center
//! remembers, newest first; the compositor draws it and sends clicks back.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use crate::notifications::NotificationId;

use super::ToastEntry;

/// Most entries the center projects; older ones stay in the service.
pub const CENTER_MAX_ENTRIES: usize = 30;
const MAX_PENDING_REQUESTS: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CenterSnapshot {
    pub open: bool,
    pub entries: Vec<ToastEntry>,
}

/// What a click in the center asks the Shell to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CenterRequest {
    Remove(NotificationId),
    ClearAll,
}

#[derive(Debug, Default)]
struct CenterState {
    snapshot: CenterSnapshot,
    revision: u64,
    requests: VecDeque<CenterRequest>,
}

#[derive(Debug, Clone, Default)]
pub struct NotificationCenterController {
    state: Arc<Mutex<CenterState>>,
}

impl NotificationCenterController {
    fn lock(&self) -> std::sync::MutexGuard<'_, CenterState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Replaces the entries (newest first); returns whether anything changed.
    pub fn publish(&self, mut entries: Vec<ToastEntry>) -> bool {
        entries.truncate(CENTER_MAX_ENTRIES);
        let mut state = self.lock();
        if state.snapshot.entries == entries {
            return false;
        }
        state.snapshot.entries = entries;
        state.revision = state.revision.wrapping_add(1);
        true
    }

    pub fn snapshot(&self) -> CenterSnapshot {
        self.lock().snapshot.clone()
    }

    pub fn revision(&self) -> u64 {
        self.lock().revision
    }

    pub fn is_open(&self) -> bool {
        self.lock().snapshot.open
    }

    pub fn set_open(&self, open: bool) {
        let mut state = self.lock();
        if state.snapshot.open != open {
            state.snapshot.open = open;
            state.revision = state.revision.wrapping_add(1);
        }
    }

    /// Win+N: opens the center, or closes it when already open.
    pub fn toggle(&self) {
        let open = self.is_open();
        self.set_open(!open);
    }

    pub fn request(&self, request: CenterRequest) {
        let mut state = self.lock();
        if state.requests.len() >= MAX_PENDING_REQUESTS {
            state.requests.pop_front();
        }
        state.requests.push_back(request);
    }

    pub fn take_requests(&self) -> Vec<CenterRequest> {
        self.lock().requests.drain(..).collect()
    }
}
