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
    /// Stable compositor-owned workspace identity; `workspace` remains display order.\n    pub workspace_id: u64,\n    pub workspace: usize,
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
#[path = "../../../tests/unit/desktop/dock_windows_tests.rs"]
mod tests;
