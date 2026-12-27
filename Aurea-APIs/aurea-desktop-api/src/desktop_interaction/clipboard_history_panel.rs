// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared state between the Shell and the compositor for the Launcher's
//! clipboard-history flyout.
//!
//! The Shell owns the history and publishes a bounded text projection. The
//! compositor draws it, and reports user intents (paste, clear, enable) back
//! as requests the Shell drains. No clipboard payload crosses this boundary
//! beyond the short previews already retained by the history service.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::clipboard::ClipboardHistoryEntryId;

/// Maximum entries the flyout presents.
pub const CLIPBOARD_PANEL_MAX_ENTRIES: usize = 25;
/// Maximum preview characters kept per entry.
pub const CLIPBOARD_PANEL_PREVIEW_CHARS: usize = 160;
/// Maximum characters of the search text.
pub const CLIPBOARD_PANEL_SEARCH_CHARS: usize = 64;
/// Maximum queued, undrained requests.
const MAX_PENDING_REQUESTS: usize = 16;
/// How long an opening flyout waits for the Launcher to become visible.
const LAUNCHER_GRACE: Duration = Duration::from_millis(750);

/// One row of the flyout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardHistoryPanelEntry {
    pub id: ClipboardHistoryEntryId,
    pub preview: String,
    /// Pinned entries are listed first and survive "Clear".
    pub pinned: bool,
}

/// The control the pointer hovers or the keyboard has selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardPanelHighlight {
    Row(usize),
    Clear,
    Enable,
}

/// Frame-safe projection of the history for rendering.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipboardHistoryPanelSnapshot {
    /// Whether the user enabled history capture.
    pub enabled: bool,
    /// Newest first.
    pub entries: Vec<ClipboardHistoryPanelEntry>,
    /// Hovered or keyboard-selected control, always valid for `entries`.
    pub highlight: Option<ClipboardPanelHighlight>,
    /// Text the user typed in the search box; empty shows every entry.
    pub search_query: String,
}

/// User intent raised by the flyout, handled by the Shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardHistoryPanelRequest {
    /// The flyout was opened; the Shell should refresh the snapshot.
    Refresh,
    /// Make this entry the live selection and insert it into the text target
    /// the compositor observed when the user clicked.
    Paste {
        id: ClipboardHistoryEntryId,
        target: crate::text_services::TextTargetGeneration,
    },
    /// Remove every retained entry except the pinned ones.
    Clear,
    /// Pin the entry, or unpin it when it is already pinned.
    TogglePin(ClipboardHistoryEntryId),
    /// The search text changed; the Shell publishes the matching entries.
    Search,
    /// Remove one entry.
    Remove(ClipboardHistoryEntryId),
    /// Turn history capture on.
    Enable,
    /// Turn history capture off and forget what was kept.
    Disable,
}

#[derive(Debug, Default)]
struct PanelState {
    open: bool,
    opened_at: Option<Instant>,
    snapshot: ClipboardHistoryPanelSnapshot,
    highlight: Option<ClipboardPanelHighlight>,
    requests: VecDeque<ClipboardHistoryPanelRequest>,
}

/// Shared controller for the clipboard-history flyout.
#[derive(Debug, Clone, Default)]
pub struct ClipboardHistoryPanelController {
    state: Arc<Mutex<PanelState>>,
}

impl ClipboardHistoryPanelController {
    fn lock(&self) -> std::sync::MutexGuard<'_, PanelState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Publishes a bounded snapshot; previews are truncated on character
    /// boundaries and control characters are flattened to spaces.
    pub fn publish(
        &self,
        enabled: bool,
        entries: impl IntoIterator<Item = (ClipboardHistoryEntryId, String)>,
    ) {
        self.publish_with_pins(
            enabled,
            entries.into_iter().map(|(id, text)| (id, text, false)),
        );
    }

    /// Like [`Self::publish`], with each entry's pinned state.
    pub fn publish_with_pins(
        &self,
        enabled: bool,
        entries: impl IntoIterator<Item = (ClipboardHistoryEntryId, String, bool)>,
    ) {
        let entries = entries
            .into_iter()
            .take(CLIPBOARD_PANEL_MAX_ENTRIES)
            .map(|(id, text, pinned)| ClipboardHistoryPanelEntry {
                id,
                preview: single_line_preview(&text),
                pinned,
            })
            .collect();
        let mut state = self.lock();
        let search_query = std::mem::take(&mut state.snapshot.search_query);
        state.snapshot = ClipboardHistoryPanelSnapshot {
            enabled,
            entries,
            highlight: None,
            search_query,
        };
        state.highlight = clamp_highlight(state.highlight, &state.snapshot);
    }

    /// Sets the search text (bounded, control characters removed) and asks
    /// the Shell to publish the matching entries. Returns whether it changed.
    pub fn set_search_query(&self, query: &str) -> bool {
        let query: String = query
            .chars()
            .filter(|c| !c.is_control())
            .take(CLIPBOARD_PANEL_SEARCH_CHARS)
            .collect();
        let mut state = self.lock();
        if state.snapshot.search_query == query {
            return false;
        }
        state.snapshot.search_query = query;
        push_bounded(&mut state.requests, ClipboardHistoryPanelRequest::Search);
        true
    }

    /// The current search text.
    pub fn search_query(&self) -> String {
        self.lock().snapshot.search_query.clone()
    }

    /// Returns an owned snapshot for one frame.
    pub fn snapshot(&self) -> ClipboardHistoryPanelSnapshot {
        let state = self.lock();
        let mut snapshot = state.snapshot.clone();
        snapshot.highlight = clamp_highlight(state.highlight, &snapshot);
        snapshot
    }

    /// Sets the hovered control; returns whether it changed.
    pub fn set_highlight(&self, highlight: Option<ClipboardPanelHighlight>) -> bool {
        let mut state = self.lock();
        let highlight = clamp_highlight(highlight, &state.snapshot);
        let changed = state.highlight != highlight;
        state.highlight = highlight;
        changed
    }

    /// Keyboard navigation: moves the selection through the rows. The first
    /// move selects the first row (`Down`) or the last (`Up`).
    pub fn move_highlight(&self, delta: i32) {
        let mut state = self.lock();
        let count = state.snapshot.entries.len();
        if !state.snapshot.enabled || count == 0 {
            return;
        }
        let next = match state.highlight {
            Some(ClipboardPanelHighlight::Row(index)) => {
                (index as i64 + i64::from(delta)).clamp(0, count as i64 - 1) as usize
            }
            _ if delta < 0 => count - 1,
            _ => 0,
        };
        state.highlight = Some(ClipboardPanelHighlight::Row(next));
    }

    /// Returns the entry under the highlighted row, if a row is highlighted.
    pub fn highlighted_entry(&self) -> Option<ClipboardHistoryEntryId> {
        let state = self.lock();
        match clamp_highlight(state.highlight, &state.snapshot)? {
            ClipboardPanelHighlight::Row(index) => state.snapshot.entries.get(index).map(|e| e.id),
            _ => None,
        }
    }

    /// Returns whether the flyout is visible.
    pub fn is_open(&self) -> bool {
        self.lock().open
    }

    /// Opens or closes the flyout; opening asks the Shell for fresh data.
    pub fn set_open(&self, open: bool) {
        let mut state = self.lock();
        if state.open == open {
            return;
        }
        state.open = open;
        state.highlight = None;
        // A search never outlives the flyout it was typed in.
        state.snapshot.search_query.clear();
        state.opened_at = open.then(Instant::now);
        if open {
            push_bounded(&mut state.requests, ClipboardHistoryPanelRequest::Refresh);
        }
    }

    /// Keeps the flyout from outliving the Launcher it is attached to. A
    /// flyout opened together with the Launcher (Win+V) is given a short
    /// grace period while the Launcher is still appearing.
    pub fn sync_launcher_visibility(&self, launcher_visible: bool) {
        let mut state = self.lock();
        if state.open
            && !launcher_visible
            && state
                .opened_at
                .is_none_or(|opened| opened.elapsed() >= LAUNCHER_GRACE)
        {
            state.open = false;
            state.opened_at = None;
        }
    }

    /// Toggles the flyout and returns the new visibility.
    pub fn toggle(&self) -> bool {
        let open = !self.is_open();
        self.set_open(open);
        open
    }

    /// Queues a user intent for the Shell.
    pub fn request(&self, request: ClipboardHistoryPanelRequest) {
        push_bounded(&mut self.lock().requests, request);
    }

    /// Drains queued intents, oldest first.
    pub fn take_requests(&self) -> Vec<ClipboardHistoryPanelRequest> {
        self.lock().requests.drain(..).collect()
    }
}

fn clamp_highlight(
    highlight: Option<ClipboardPanelHighlight>,
    snapshot: &ClipboardHistoryPanelSnapshot,
) -> Option<ClipboardPanelHighlight> {
    match highlight? {
        ClipboardPanelHighlight::Row(index)
            if snapshot.enabled && index < snapshot.entries.len() =>
        {
            Some(ClipboardPanelHighlight::Row(index))
        }
        ClipboardPanelHighlight::Clear if snapshot.enabled => Some(ClipboardPanelHighlight::Clear),
        ClipboardPanelHighlight::Enable if !snapshot.enabled => {
            Some(ClipboardPanelHighlight::Enable)
        }
        _ => None,
    }
}

fn push_bounded(
    queue: &mut VecDeque<ClipboardHistoryPanelRequest>,
    request: ClipboardHistoryPanelRequest,
) {
    if queue.len() >= MAX_PENDING_REQUESTS {
        queue.pop_front();
    }
    queue.push_back(request);
}

fn single_line_preview(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(CLIPBOARD_PANEL_PREVIEW_CHARS)
        .collect::<String>()
        .trim()
        .to_owned()
}
