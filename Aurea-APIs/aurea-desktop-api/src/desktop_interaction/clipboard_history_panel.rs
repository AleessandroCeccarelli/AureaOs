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
/// Maximum queued, undrained requests.
const MAX_PENDING_REQUESTS: usize = 16;
/// How long an opening flyout waits for the Launcher to become visible.
const LAUNCHER_GRACE: Duration = Duration::from_millis(750);

/// One row of the flyout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardHistoryPanelEntry {
    pub id: ClipboardHistoryEntryId,
    pub preview: String,
}

/// Frame-safe projection of the history for rendering.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipboardHistoryPanelSnapshot {
    /// Whether the user enabled history capture.
    pub enabled: bool,
    /// Newest first.
    pub entries: Vec<ClipboardHistoryPanelEntry>,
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
    /// Remove every retained entry.
    Clear,
    /// Turn history capture on.
    Enable,
}

#[derive(Debug, Default)]
struct PanelState {
    open: bool,
    opened_at: Option<Instant>,
    snapshot: ClipboardHistoryPanelSnapshot,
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
        let entries = entries
            .into_iter()
            .take(CLIPBOARD_PANEL_MAX_ENTRIES)
            .map(|(id, text)| ClipboardHistoryPanelEntry {
                id,
                preview: single_line_preview(&text),
            })
            .collect();
        self.lock().snapshot = ClipboardHistoryPanelSnapshot { enabled, entries };
    }

    /// Returns an owned snapshot for one frame.
    pub fn snapshot(&self) -> ClipboardHistoryPanelSnapshot {
        self.lock().snapshot.clone()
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
