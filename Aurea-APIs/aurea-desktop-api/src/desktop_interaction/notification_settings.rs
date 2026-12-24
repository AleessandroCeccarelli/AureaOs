// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared state of the "Notifications" page of System Settings.
//!
//! The Shell owns the real services (notification policy, push registrations)
//! and publishes a small projection here; the compositor draws it and turns
//! clicks into requests the Shell applies. Nothing in this projection is a
//! working control unless the Shell published it as available.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

/// Most registered applications shown; the rest stay manageable by removing others.
pub const SETTINGS_MAX_PUSH_APPS: usize = 5;
const MAX_PENDING_REQUESTS: usize = 16;
const TEXT_LIMIT: usize = 80;

/// One application registered for push.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushAppEntry {
    /// Bus name of the application; with `token`, identifies the registration.
    pub app: String,
    pub token: String,
    /// Name the application gave itself, shown in the list.
    pub description: String,
}

/// What the page shows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NotificationSettingsSnapshot {
    /// Do Not Disturb is on (priority-only mode).
    pub do_not_disturb: bool,
    /// Push is running; when false the push rows say it is unavailable.
    pub push_available: bool,
    pub push_server: String,
    pub push_apps: Vec<PushAppEntry>,
    /// Text being typed in the server field; `None` when it is not edited.
    /// Filled by the compositor from the text field, never by the Shell.
    pub server_edit: Option<String>,
    /// The last address the user confirmed was refused.
    pub push_server_rejected: bool,
}

/// What a click on the page asks the Shell to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotificationSettingsRequest {
    SetDoNotDisturb(bool),
    RemovePushApp {
        app: String,
        token: String,
    },
    /// The user confirmed a new push server address (not yet validated).
    SetPushServer(String),
}

#[derive(Debug, Default)]
struct PageState {
    snapshot: NotificationSettingsSnapshot,
    revision: u64,
    server_rejected: bool,
    requests: VecDeque<NotificationSettingsRequest>,
}

#[derive(Debug, Clone, Default)]
pub struct NotificationSettingsController {
    state: Arc<Mutex<PageState>>,
}

impl NotificationSettingsController {
    fn lock(&self) -> std::sync::MutexGuard<'_, PageState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Replaces the projection; returns whether it changed.
    pub fn publish(&self, mut snapshot: NotificationSettingsSnapshot) -> bool {
        snapshot.push_apps.truncate(SETTINGS_MAX_PUSH_APPS);
        for app in &mut snapshot.push_apps {
            app.description = app.description.chars().take(TEXT_LIMIT).collect();
        }
        snapshot.push_server = snapshot.push_server.chars().take(TEXT_LIMIT).collect();
        // Edit state belongs to the compositor; the Shell cannot set it.
        snapshot.server_edit = None;
        snapshot.push_server_rejected = false;
        let mut state = self.lock();
        if state.snapshot == snapshot {
            return false;
        }
        state.snapshot = snapshot;
        state.revision = state.revision.wrapping_add(1);
        true
    }

    pub fn snapshot(&self) -> NotificationSettingsSnapshot {
        let state = self.lock();
        let mut snapshot = state.snapshot.clone();
        snapshot.push_server_rejected = state.server_rejected;
        snapshot
    }

    /// Records whether the last confirmed server address was refused.
    pub fn set_server_rejected(&self, rejected: bool) {
        let mut state = self.lock();
        if state.server_rejected != rejected {
            state.server_rejected = rejected;
            state.revision = state.revision.wrapping_add(1);
        }
    }

    pub fn revision(&self) -> u64 {
        self.lock().revision
    }

    pub fn request(&self, request: NotificationSettingsRequest) {
        let mut state = self.lock();
        if state.requests.len() >= MAX_PENDING_REQUESTS {
            state.requests.pop_front();
        }
        state.requests.push_back(request);
    }

    pub fn take_requests(&self) -> Vec<NotificationSettingsRequest> {
        self.lock().requests.drain(..).collect()
    }
}
