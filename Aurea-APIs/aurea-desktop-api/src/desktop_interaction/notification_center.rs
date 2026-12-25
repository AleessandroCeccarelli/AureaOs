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
/// Scroll distance that moves the list by one entry; one wheel notch.
pub const CENTER_SCROLL_PIXELS_PER_ROW: f32 = 48.0;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CenterSnapshot {
    pub open: bool,
    pub entries: Vec<ToastEntry>,
    /// Index of the entry at the top of the list; always below
    /// `entries.len()`. Drawing clamps it further to what fits.
    pub first_visible: usize,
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
    /// Scroll distance not yet worth a whole entry.
    scroll_remainder: f32,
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
        let last = state.snapshot.entries.len().saturating_sub(1);
        state.snapshot.first_visible = state.snapshot.first_visible.min(last);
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
            // Every opening starts at the newest entry.
            state.snapshot.first_visible = 0;
            state.scroll_remainder = 0.0;
            state.revision = state.revision.wrapping_add(1);
        }
    }

    /// Scrolls by `pixels` (positive = towards older entries). `visible` is how
    /// many entries fit on the output the pointer is on. Returns whether the
    /// list moved.
    pub fn scroll_by_pixels(&self, pixels: f32, visible: usize) -> bool {
        if !pixels.is_finite() {
            return false;
        }
        let mut state = self.lock();
        let count = state.snapshot.entries.len();
        let last_first = count.saturating_sub(visible);
        if last_first == 0 {
            state.scroll_remainder = 0.0;
            return false;
        }
        state.scroll_remainder += pixels;
        let rows = (state.scroll_remainder / CENTER_SCROLL_PIXELS_PER_ROW).trunc();
        state.scroll_remainder -= rows * CENTER_SCROLL_PIXELS_PER_ROW;
        let current = state.snapshot.first_visible.min(last_first);
        let target = (current as f32 + rows).clamp(0.0, last_first as f32) as usize;
        if target == state.snapshot.first_visible {
            return false;
        }
        state.snapshot.first_visible = target;
        state.revision = state.revision.wrapping_add(1);
        true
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
