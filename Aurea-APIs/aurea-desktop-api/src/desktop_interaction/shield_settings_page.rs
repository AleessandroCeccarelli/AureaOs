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
///
/// Request lifecycle is represented without optimistic preference updates:
/// submission acceptance is returned by submit_request; Applying means the
/// Shell has started the asynchronous transition; preferences change only
/// after the Shell publishes its confirmed persisted result; last_error
/// describes a failed transition. A return to Idle with unchanged preferences
/// is not evidence that a requested change succeeded.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShieldSettingsPageSnapshot {
    pub available: bool,
    pub preferences: ShieldProtectionSettings,
    pub effective: ShieldProtectionState,
    pub operation: ShieldSettingsPageOperation,
    pub last_error: Option<ShieldSettingsPageError>,
    /// True only when the most recent asynchronous page request was confirmed.
    pub last_change_applied: bool,
    pub revision: u64,
}

/// Typed user intent originating from the Settings surface.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShieldSettingsPageRequest {
    SetEnabled(bool),
    SetProfile(ShieldProtectionProfile),
}

/// Immediate result of submitting a page request to the bounded channel.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShieldSettingsPageRequestStatus {
    /// The request was accepted and is waiting for Shell processing.
    Accepted,
    /// The Shield page is not currently available.
    Unavailable,
    /// The Shell has already published an operation in progress.
    Applying,
    /// Another request is already waiting for Shell processing.
    QueueFull,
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
    ///
    /// The revision advances only when visible authoritative state changes,
    /// including operation and error transitions. A repeated identical
    /// publication is ignored so consumers can use revision for invalidation.
    pub fn publish(&self, mut snapshot: ShieldSettingsPageSnapshot) -> bool {
        let mut state = self.lock();
        if state.snapshot.available == snapshot.available
            && state.snapshot.preferences == snapshot.preferences
            && state.snapshot.effective == snapshot.effective
            && state.snapshot.operation == snapshot.operation
            && state.snapshot.last_error == snapshot.last_error
            && state.snapshot.last_change_applied == snapshot.last_change_applied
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

    /// Queues a typed request and returns an explicit reason when it is rejected.
    ///
    /// Accepted means the request is queued for Shell processing, not that the
    /// requested preference has been persisted or applied.
    pub fn submit_request(
        &self,
        request: ShieldSettingsPageRequest,
    ) -> ShieldSettingsPageRequestStatus {
        let mut state = self.lock();
        if !state.snapshot.available {
            return ShieldSettingsPageRequestStatus::Unavailable;
        }
        if state.snapshot.operation == ShieldSettingsPageOperation::Applying {
            return ShieldSettingsPageRequestStatus::Applying;
        }
        if state.requests.len() >= MAX_PENDING_REQUESTS {
            return ShieldSettingsPageRequestStatus::QueueFull;
        }
        state.requests.push_back(request);
        ShieldSettingsPageRequestStatus::Accepted
    }

    /// Compatibility convenience for callers that only need acceptance.
    ///
    /// Use submit_request when the presentation must distinguish rejection causes.
    pub fn request(&self, request: ShieldSettingsPageRequest) -> bool {
        self.submit_request(request) == ShieldSettingsPageRequestStatus::Accepted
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
            last_change_applied: false,
            revision: 0,
        }
    }
}
