// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared compositor-owned running-window snapshots for the desktop Dock.

use std::sync::{Arc, RwLock};

/// Stable identifier for one mapped Wayland toplevel during its lifetime.
pub type DockWindowId = u64;

/// Immutable metadata for one window visible to the desktop shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockWindowSnapshot {
    pub window_id: DockWindowId,
    pub app_id: String,
    pub title: String,
    pub workspace: usize,
    pub focused: bool,
    pub minimized: bool,
}

/// Thread-safe latest snapshot shared by the compositor and Shell.
#[derive(Debug, Clone, Default)]
pub struct DockWindowsController {
    snapshot: Arc<RwLock<Vec<DockWindowSnapshot>>>,
}

impl DockWindowsController {
    /// Publishes an authoritative snapshot, replacing closed or stale windows.
    /// Duplicate IDs are ignored after their first occurrence.
    pub fn publish(&self, windows: impl IntoIterator<Item = DockWindowSnapshot>) -> bool {
        let mut next = Vec::new();
        for window in windows {
            if next
                .iter()
                .any(|existing: &DockWindowSnapshot| existing.window_id == window.window_id)
            {
                continue;
            }
            next.push(window);
        }
        let mut current = self
            .snapshot
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *current == next {
            return false;
        }
        *current = next;
        true
    }

    /// Returns an owned, internally consistent snapshot for Shell presentation.
    pub fn snapshot(&self) -> Vec<DockWindowSnapshot> {
        self.snapshot
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::{DockWindowSnapshot, DockWindowsController};

    fn window(id: u64, title: &str) -> DockWindowSnapshot {
        DockWindowSnapshot {
            window_id: id,
            app_id: format!("org.aureaos.test{id}"),
            title: title.to_owned(),
            workspace: 0,
            focused: false,
            minimized: false,
        }
    }

    #[test]
    fn publish_replaces_closed_windows_and_preserves_order() {
        let controller = DockWindowsController::default();
        assert!(controller.publish([window(1, "one"), window(2, "two")]));
        assert!(controller.publish([window(2, "two"), window(3, "three")]));
        assert_eq!(
            controller
                .snapshot()
                .iter()
                .map(|item| item.window_id)
                .collect::<Vec<_>>(),
            vec![2, 3]
        );
    }

    #[test]
    fn publish_ignores_duplicate_ids_and_keeps_first_record() {
        let controller = DockWindowsController::default();
        assert!(controller.publish([window(7, "first"), window(7, "duplicate")]));
        let snapshot = controller.snapshot();
        assert_eq!(snapshot.len(), 1);
        assert_eq!(snapshot[0].title, "first");
    }

    #[test]
    fn unchanged_snapshot_does_not_report_a_change() {
        let controller = DockWindowsController::default();
        let snapshot = [window(4, "four")];
        assert!(controller.publish(snapshot.clone()));
        assert!(!controller.publish(snapshot));
    }
}
