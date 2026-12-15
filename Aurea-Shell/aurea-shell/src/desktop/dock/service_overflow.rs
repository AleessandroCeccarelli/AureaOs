// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Focus and activation state for the Dock's non-essential service overflow.

use super::system_status::{SystemService, SystemServiceGroups};

/// State of the compact service-overflow popover.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServiceOverflow {
    open: bool,
    focused_service_id: Option<String>,
}

impl ServiceOverflow {
    pub const fn is_open(&self) -> bool {
        self.open
    }

    pub fn focused_service_id(&self) -> Option<&str> {
        self.focused_service_id.as_deref()
    }

    pub fn open(&mut self) {
        self.open = true;
        self.focused_service_id = None;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.focused_service_id = None;
    }

    pub fn toggle(&mut self) {
        if self.open {
            self.close();
        } else {
            self.open();
        }
    }

    /// Focuses an item only when it belongs to the current overflow group.
    pub fn focus(&mut self, service_id: Option<&str>, groups: &SystemServiceGroups) -> bool {
        if !self.open {
            self.focused_service_id = None;
            return false;
        }
        let next = service_id.filter(|id| {
            groups
                .overflow
                .iter()
                .any(|service| service.id.as_str() == *id)
        });
        let changed = self.focused_service_id.as_deref() != next;
        self.focused_service_id = next.map(str::to_owned);
        changed
    }

    /// Resolves a click to a typed service entry from the current overflow.
    ///
    /// The caller dispatches the returned identity to the owning system
    /// service; this Dock model never performs device operations itself.
    pub fn activate(
        &self,
        service_id: &str,
        groups: &SystemServiceGroups,
    ) -> Option<SystemService> {
        self.open
            .then(|| {
                groups
                    .overflow
                    .iter()
                    .find(|service| service.id == service_id)
            })
            .flatten()
            .cloned()
    }

    pub fn activate_focused(&self, groups: &SystemServiceGroups) -> Option<SystemService> {
        self.focused_service_id
            .as_deref()
            .and_then(|id| self.activate(id, groups))
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/desktop/dock/service_overflow_tests.rs"]
mod tests;
