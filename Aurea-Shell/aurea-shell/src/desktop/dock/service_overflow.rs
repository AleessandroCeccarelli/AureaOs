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
mod tests {
    use super::ServiceOverflow;
    use crate::desktop::dock::{SystemService, SystemServiceGroups, SystemServiceKind};

    fn groups() -> SystemServiceGroups {
        SystemServiceGroups {
            visible: vec![SystemService {
                id: "usb:visible".into(),
                name: "USB drive".into(),
                kind: SystemServiceKind::Usb,
            }],
            overflow: vec![
                SystemService {
                    id: "printer:office".into(),
                    name: "Office printer".into(),
                    kind: SystemServiceKind::Printer,
                },
                SystemService {
                    id: "storage:backup".into(),
                    name: "Backup disk".into(),
                    kind: SystemServiceKind::RemovableStorage,
                },
            ],
        }
    }

    #[test]
    fn only_overflow_entries_can_be_focused_or_activated() {
        let groups = groups();
        let mut panel = ServiceOverflow::default();
        panel.open();
        assert!(panel.focus(Some("printer:office"), &groups));
        assert_eq!(
            panel.activate_focused(&groups).map(|service| service.id),
            Some("printer:office".into())
        );
        assert!(!panel.focus(Some("usb:visible"), &groups));
        assert_eq!(panel.activate("usb:visible", &groups), None);
    }

    #[test]
    fn closed_panel_cannot_activate_a_stale_service_identity() {
        let groups = groups();
        let mut panel = ServiceOverflow::default();
        panel.open();
        panel.focus(Some("storage:backup"), &groups);
        panel.close();
        assert_eq!(panel.activate_focused(&groups), None);
    }

    #[test]
    fn toggling_the_panel_resets_keyboard_focus() {
        let groups = groups();
        let mut panel = ServiceOverflow::default();
        panel.toggle();
        panel.focus(Some("printer:office"), &groups);
        panel.toggle();
        assert!(!panel.is_open());
        assert_eq!(panel.focused_service_id(), None);
    }
}
