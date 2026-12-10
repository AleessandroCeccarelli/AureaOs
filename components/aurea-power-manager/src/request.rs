// SPDX-License-Identifier: GPL-3.0-or-later
//! Single-request domain model and immutable public snapshot.
use crate::{PowerAction, PowerRequestState};
use std::time::{Duration, Instant};

#[derive(Debug)]
pub struct PowerRequest {
    id: String,
    action: PowerAction,
    caller: String,
    state: PowerRequestState,
    detail: String,
    expires_at: Instant,
}

impl PowerRequest {
    pub(crate) fn new(
        id: String,
        action: PowerAction,
        caller: String,
        now: Instant,
        lifetime: Duration,
    ) -> Self {
        Self {
            id,
            action,
            caller,
            state: PowerRequestState::AwaitingConfirmation,
            detail: "Awaiting explicit Shell confirmation".into(),
            expires_at: now + lifetime,
        }
    }

    pub(crate) fn transition(&mut self, next: PowerRequestState, detail: impl Into<String>) {
        debug_assert!(self.state.can_transition_to(next));
        self.state = next;
        self.detail = detail.into();
    }

    pub(crate) fn is_expired_at(&self, now: Instant) -> bool {
        now >= self.expires_at
    }

    pub(crate) fn caller(&self) -> &str {
        &self.caller
    }

    pub(crate) fn action(&self) -> PowerAction {
        self.action
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn state(&self) -> PowerRequestState {
        self.state
    }

    pub(crate) fn snapshot(&self) -> PowerRequestSnapshot {
        PowerRequestSnapshot {
            id: self.id.clone(),
            action: self.action,
            state: self.state,
            detail: self.detail.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerRequestSnapshot {
    pub id: String,
    pub action: PowerAction,
    pub state: PowerRequestState,
    pub detail: String,
}
