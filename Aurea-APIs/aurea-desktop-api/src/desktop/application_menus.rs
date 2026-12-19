// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Latest application-owned menu bar published by the Shell to the compositor.
//!
//! The snapshot is metadata only. It does not grant authority to invoke a
//! command; applications remain responsible for executing and validating it.

use std::{
    collections::VecDeque,
    sync::{Arc, RwLock},
};

use crate::{
    application::ApplicationId, application_menu_requests::ApplicationMenuBarInvocation,
    menus::MenuCommand,
};

use crate::application_menu_requests::ApplicationMenuBarRequest;

/// Maximum number of menu activations awaiting delivery to the focused app.
pub const MAX_PENDING_APPLICATION_MENU_INVOCATIONS: usize = 32;

#[derive(Debug, Clone, Default)]
struct ApplicationMenuBarState {
    snapshot: ApplicationMenuBarSnapshot,
    pending: VecDeque<ApplicationMenuBarInvocation>,
}

/// Immutable menu-bar state for the currently focused application.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ApplicationMenuBarSnapshot {
    pub revision: u64,
    pub request: Option<ApplicationMenuBarRequest>,
}

#[derive(Debug, Clone, Default)]
pub struct ApplicationMenuBarController {
    state: Arc<RwLock<ApplicationMenuBarState>>,
}

impl ApplicationMenuBarController {
    pub fn new() -> Self {
        Self::default()
    }

    /// Publishes a new owner/menu model, or None when no application menu is active.
    /// Returns false when the visible semantic state did not change.
    pub fn publish(&self, request: Option<ApplicationMenuBarRequest>) -> bool {
        let mut state = self
            .state
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.snapshot.request == request {
            return false;
        }
        state.snapshot.revision = state.snapshot.revision.wrapping_add(1);
        state.snapshot.request = request;
        // A queued activation belongs to the exact focused-app snapshot that
        // produced it. Never deliver it after focus or menu ownership changes.
        state.pending.clear();
        true
    }

    /// Returns a consistent owned snapshot for one compositor scene build.
    pub fn snapshot(&self) -> ApplicationMenuBarSnapshot {
        self.state
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .snapshot
            .clone()
    }

    /// Queues an enabled command from the currently published menu.
    ///
    /// The controller derives the recipient from the trusted published
    /// request; callers cannot supply an ApplicationId. A changed focus/menu
    /// publication clears queued activations before they can reach another app.
    pub fn dispatch(&self, command: MenuCommand) -> bool {
        let mut state = self
            .state
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(request) = state.snapshot.request.clone() else {
            return false;
        };
        let application = request.application().clone();
        let available = request
            .menu_bar()
            .menus()
            .iter()
            .flat_map(|menu| menu.items())
            .any(|item| item.command == command && item.is_enabled());
        if !available || state.pending.len() >= MAX_PENDING_APPLICATION_MENU_INVOCATIONS {
            return false;
        }
        state
            .pending
            .push_back(ApplicationMenuBarInvocation::new(application, command));
        true
    }

    /// Takes the oldest activation only for the authenticated application
    /// identity supplied by its trusted transport adapter.
    pub fn take_invocation_for(
        &self,
        authenticated_application: &ApplicationId,
    ) -> Option<ApplicationMenuBarInvocation> {
        let mut state = self
            .state
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let front = state.pending.front()?;
        if front.application() != authenticated_application {
            return None;
        }
        state.pending.pop_front()
    }

    /// Drops queued activations when the active application's transport closes.
    pub fn clear_pending(&self) {
        self.state
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pending
            .clear();
    }
}

#[cfg(test)]
#[path = "../../tests/unit/desktop/application_menus_tests.rs"]
mod tests;
