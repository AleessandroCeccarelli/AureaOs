// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Bounded compositor/Shell contract for the Aurea Shield Settings page.
//!
//! The Shell is the only publisher and request consumer. The compositor receives
//! immutable snapshots and may enqueue typed user intent; it never configures
//! Shield services or infers effective protection from saved preferences.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use crate::security::{
    ShieldProtectionProfile, ShieldProtectionSettings, ShieldProtectionState,
};

const MAX_PENDING_REQUESTS: usize = 1;

/// Page-level operation currently being applied by the Shell.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ShieldSettingsPageOperation {
    #[default]
    Idle,
    Applying,
}

/// Presentation-safe error category; no service or filesystem detail crosses the boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShieldSettingsPageError {
    Unavailable,
    TransitionFailed,
}

/// Immutable data required to render the Shield page.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShieldSettingsPageSnapshot {
    pub available: bool,
    pub preferences: ShieldProtectionSettings,
    pub effective: ShieldProtectionState,
    pub operation: ShieldSettingsPageOperation,
    pub last_error: Option<ShieldSettingsPageError>,
    pub revision: u64,
}

/// Typed user intent originating from the Settings surface.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShieldSettingsPageRequest {
    SetEnabled(bool),
    SetProfile(ShieldProtectionProfile),
}

#[derive(Debug, Default)]
struct PageState {
    snapshot: ShieldSettingsPageSnapshot,
    requests: VecDeque<ShieldSettingsPageRequest>,
}

/// Shared publication and bounded request channel for the Shield Settings page.
#[derive(Clone, Debug, Default)]
pub struct ShieldSettingsPageController {
    state: Arc<Mutex<PageState>>,
}

impl ShieldSettingsPageController {
    fn lock(&self) -> std::sync::MutexGuard<'_, PageState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Publishes one authoritative Shell snapshot.
    pub fn publish(&self, mut snapshot: ShieldSettingsPageSnapshot) -> bool {
        let mut state = self.lock();
        if state.snapshot.available == snapshot.available
            && state.snapshot.preferences == snapshot.preferences
            && state.snapshot.effective == snapshot.effective
            && state.snapshot.operation == snapshot.operation
            && state.snapshot.last_error == snapshot.last_error
        {
            return false;
        }
        let Some(revision) = state.snapshot.revision.checked_add(1) else {
            return false;
        };
        snapshot.revision = revision;
        state.snapshot = snapshot;
        true
    }

    /// Returns one consistent immutable page snapshot.
    pub fn snapshot(&self) -> ShieldSettingsPageSnapshot {
        self.lock().snapshot
    }

    /// Queues a typed user request, rejecting rather than overwriting when full.
    pub fn request(&self, request: ShieldSettingsPageRequest) -> bool {
        let mut state = self.lock();
        if !state.snapshot.available
            || state.snapshot.operation == ShieldSettingsPageOperation::Applying
            || state.requests.len() >= MAX_PENDING_REQUESTS
        {
            return false;
        }
        state.requests.push_back(request);
        true
    }

    /// Drains the requests for processing by the Shell owner thread.
    pub fn take_requests(&self) -> Vec<ShieldSettingsPageRequest> {
        self.lock().requests.drain(..).collect()
    }
}

impl Default for ShieldSettingsPageSnapshot {
    fn default() -> Self {
        Self {
            available: false,
            preferences: ShieldProtectionSettings::default_enabled(),
            effective: ShieldProtectionState::Starting,
            operation: ShieldSettingsPageOperation::Idle,
            last_error: None,
            revision: 0,
        }
    }
}
