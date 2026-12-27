// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared state between the Shell and the compositor for notification toasts.
//!
//! The Shell's notification service decides what is shown and publishes a
//! bounded projection. The compositor draws it and reports what the user did
//! (close one, close all, press an action) as requests the Shell drains. The
//! compositor never decides policy: it cannot invent, reorder or keep a
//! notification alive.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use super::notification_toast_motion::{TOAST_APPEAR_FOR, appear_progress};
use crate::notifications::{NotificationAction, NotificationId, NotificationUrgency};

/// Toasts kept in the projection; the center still holds the rest.
pub const TOAST_MAX_ENTRIES: usize = 8;
/// Characters kept of a toast title.
pub const TOAST_TITLE_CHARS: usize = 120;
/// Characters kept of a toast body.
pub const TOAST_BODY_CHARS: usize = 400;
/// Characters kept of the application name.
pub const TOAST_APP_NAME_CHARS: usize = 64;
/// Maximum queued, undrained requests.
const MAX_PENDING_REQUESTS: usize = 32;

/// One notification as the compositor draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastEntry {
    pub id: NotificationId,
    /// Display name of the sending application, resolved by the Shell.
    /// `None` when the sender is not a known application; the compositor
    /// then shows the localized generic name.
    pub app_name: Option<String>,
    pub title: String,
    pub body: Option<String>,
    pub urgency: NotificationUrgency,
    pub actions: Vec<NotificationAction>,
}

/// The control under the pointer, for hover feedback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastHover {
    Card(usize),
    Close(usize),
    Action(usize, usize),
    ClearAll,
}

/// What the compositor draws in one frame; newest notification first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ToastSnapshot {
    pub entries: Vec<ToastEntry>,
    pub hover: Option<ToastHover>,
    /// Appearance progress of each entry, 0.0 (just arrived) to 1.0 (settled);
    /// same order as `entries`. See `notification_toast_motion`.
    pub appear: Vec<f32>,
}

/// What the user asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToastRequest {
    Dismiss(NotificationId),
    DismissAll,
    Invoke {
        id: NotificationId,
        action_id: String,
        /// `xdg_activation_v1` token the compositor obtained for this click,
        /// so the app can raise its window. Forwarded ahead of the action.
        activation_token: Option<String>,
    },
}

#[derive(Debug, Default)]
struct ToastState {
    entries: Vec<ToastEntry>,
    hover: Option<ToastHover>,
    revision: u64,
    requests: VecDeque<ToastRequest>,
    /// When each shown notification first reached the screen.
    first_seen: HashMap<NotificationId, Instant>,
}

/// Shared controller for notification toasts.
#[derive(Debug, Clone, Default)]
pub struct NotificationToastController {
    state: Arc<Mutex<ToastState>>,
}

impl NotificationToastController {
    fn lock(&self) -> std::sync::MutexGuard<'_, ToastState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Replaces the projection with `entries` (newest first). Text is
    /// flattened to single lines and truncated on character boundaries.
    pub fn publish(&self, entries: impl IntoIterator<Item = ToastEntry>) {
        let entries: Vec<ToastEntry> = entries
            .into_iter()
            .take(TOAST_MAX_ENTRIES)
            .map(|mut entry| {
                entry.app_name = entry
                    .app_name
                    .map(|name| flatten(&name, TOAST_APP_NAME_CHARS))
                    .filter(|name| !name.is_empty());
                entry.title = flatten(&entry.title, TOAST_TITLE_CHARS);
                entry.body = entry
                    .body
                    .map(|body| flatten(&body, TOAST_BODY_CHARS))
                    .filter(|body| !body.is_empty());
                entry
            })
            .collect();
        let mut state = self.lock();
        if state.entries == entries {
            return;
        }
        let now = Instant::now();
        let mut seen = std::mem::take(&mut state.first_seen);
        state.first_seen = entries
            .iter()
            .map(|entry| (entry.id.clone(), seen.remove(&entry.id).unwrap_or(now)))
            .collect();
        state.entries = entries;
        state.revision = state.revision.wrapping_add(1);
        // A hover on a control that no longer exists must not linger.
        state.hover = state
            .hover
            .filter(|hover| hover_exists(*hover, &state.entries));
    }

    pub fn snapshot(&self) -> ToastSnapshot {
        let state = self.lock();
        let now = Instant::now();
        ToastSnapshot {
            entries: state.entries.clone(),
            hover: state.hover,
            appear: state
                .entries
                .iter()
                .map(|entry| {
                    state.first_seen.get(&entry.id).map_or(1.0, |at| {
                        appear_progress(now.saturating_duration_since(*at))
                    })
                })
                .collect(),
        }
    }

    /// Whether a toast is still arriving, so frames must keep being drawn.
    pub fn is_animating(&self) -> bool {
        let state = self.lock();
        let now = Instant::now();
        state
            .first_seen
            .values()
            .any(|at| now.saturating_duration_since(*at) < TOAST_APPEAR_FOR)
    }

    /// Changes whenever the projection or the hover changes, so the
    /// compositor can schedule a frame only when needed.
    pub fn revision(&self) -> u64 {
        self.lock().revision
    }

    pub fn is_empty(&self) -> bool {
        self.lock().entries.is_empty()
    }

    /// Sets the hovered control; returns whether it changed.
    pub fn set_hover(&self, hover: Option<ToastHover>) -> bool {
        let mut state = self.lock();
        let hover = hover.filter(|hover| hover_exists(*hover, &state.entries));
        if state.hover == hover {
            return false;
        }
        state.hover = hover;
        state.revision = state.revision.wrapping_add(1);
        true
    }

    pub fn request(&self, request: ToastRequest) {
        let mut state = self.lock();
        if state.requests.len() >= MAX_PENDING_REQUESTS {
            state.requests.pop_front();
        }
        state.requests.push_back(request);
    }

    pub fn take_requests(&self) -> Vec<ToastRequest> {
        self.lock().requests.drain(..).collect()
    }
}

fn hover_exists(hover: ToastHover, entries: &[ToastEntry]) -> bool {
    match hover {
        ToastHover::Card(index) | ToastHover::Close(index) => index < entries.len(),
        ToastHover::Action(index, action) => entries
            .get(index)
            .is_some_and(|entry| action < entry.actions.len()),
        ToastHover::ClearAll => entries.len() >= 2,
    }
}

/// One line, control characters turned into spaces, at most `limit` characters.
fn flatten(text: &str, limit: usize) -> String {
    let mut out = String::new();
    let mut last_space = true;
    for character in text.chars() {
        let character = if character.is_control() || character.is_whitespace() {
            ' '
        } else {
            character
        };
        if character == ' ' {
            if last_space {
                continue;
            }
            last_space = true;
        } else {
            last_space = false;
        }
        out.push(character);
        if out.chars().count() >= limit {
            break;
        }
    }
    out.trim_end().to_owned()
}
