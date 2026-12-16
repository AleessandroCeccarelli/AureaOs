// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Latest application-owned menu bar published by the Shell to the compositor.
//!
//! The snapshot is metadata only. It does not grant authority to invoke a
//! command; applications remain responsible for executing and validating it.

use std::sync::{Arc, RwLock};

use crate::application_menu_requests::ApplicationMenuBarRequest;

/// Immutable menu-bar state for the currently focused application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationMenuBarSnapshot {
    pub revision: u64,
    pub request: Option<ApplicationMenuBarRequest>,
}

#[derive(Debug, Clone, Default)]
pub struct ApplicationMenuBarController {
    state: Arc<RwLock<ApplicationMenuBarSnapshot>>,
}

impl Default for ApplicationMenuBarSnapshot {
    fn default() -> Self {
        Self { revision: 0, request: None }
    }
}

impl ApplicationMenuBarController {
    pub fn new() -> Self {
        Self::default()
    }

    /// Publishes a new owner/menu model, or None when no application menu is active.
    /// Returns false when the visible semantic state did not change.
    pub fn publish(&self, request: Option<ApplicationMenuBarRequest>) -> bool {
        let mut state = self.state.write().unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.request == request {
            return false;
        }
        state.revision = state.revision.wrapping_add(1);
        state.request = request;
        true
    }

    /// Returns a consistent owned snapshot for one compositor scene build.
    pub fn snapshot(&self) -> ApplicationMenuBarSnapshot {
        self.state.read().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/desktop/application_menus_tests.rs"]
mod tests;
