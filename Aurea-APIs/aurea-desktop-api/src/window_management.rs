// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Independent Snap and automatic-tiling preferences shared by Shell and compositor.

use std::sync::{
    Arc, RwLock,
    atomic::{AtomicU64, Ordering},
};

/// User-facing window-management switches.
///
/// Snap controls explicit placement helpers (edge snapping and Snap Layouts).
/// Tiling controls automatic compositor placement. Neither switch changes the
/// other, and changing a switch does not rewrite workspace layout preferences.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowManagementPreferences {
    pub snap_enabled: bool,
    pub automatic_tiling_enabled: Vec<bool>,
}

impl Default for WindowManagementPreferences {
    fn default() -> Self {
        Self {
            snap_enabled: true,
            automatic_tiling_enabled: vec![false; 4],
        }
    }
}

/// Shared, revisioned window-management preferences.
#[derive(Debug, Clone)]
pub struct WindowManagementSettingsController {
    preferences: Arc<RwLock<WindowManagementPreferences>>,
    revision: Arc<AtomicU64>,
}

impl Default for WindowManagementSettingsController {
    fn default() -> Self {
        Self {
            preferences: Arc::new(RwLock::new(WindowManagementPreferences::default())),
            revision: Arc::new(AtomicU64::new(0)),
        }
    }
}

impl WindowManagementSettingsController {
    /// Returns an owned snapshot of both independent switches.
    pub fn snapshot(&self) -> WindowManagementPreferences {
        self.preferences
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Enables or disables explicit Snap placement without changing Tiling.
    pub fn set_snap_enabled(&self, enabled: bool) {
        self.update(|preferences| preferences.snap_enabled = enabled);
    }

    /// Enables or disables automatic Tiling without changing Snap or the
    /// selected per-workspace tiling layout.
    pub fn set_automatic_tiling_enabled(&self, workspace: usize, enabled: bool) -> bool {
        if workspace >= self.snapshot().automatic_tiling_enabled.len() {
            return false;
        }
        self.update(|preferences| preferences.automatic_tiling_enabled[workspace] = enabled);
        true
    }

    /// Adds a default automatic-tiling preference for a newly created workspace.
    pub(crate) fn append_workspace(&self) {
        self.update(|preferences| preferences.automatic_tiling_enabled.push(false));
    }

    /// Removes one workspace preference while retaining the order of the rest.
    pub(crate) fn remove_workspace(&self, workspace: usize) -> bool {
        let mut current = self
            .preferences
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if workspace >= current.automatic_tiling_enabled.len()
            || current.automatic_tiling_enabled.len() <= 1
        {
            return false;
        }
        current.automatic_tiling_enabled.remove(workspace);
        self.revision.fetch_add(1, Ordering::Release);
        true
    }

    /// Monotonic revision used by the compositor to avoid redundant updates.
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    fn update(&self, change: impl FnOnce(&mut WindowManagementPreferences)) {
        let mut current = self
            .preferences
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let previous = current.clone();
        change(&mut current);
        if *current != previous {
            self.revision.fetch_add(1, Ordering::Release);
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/window_management_tests.rs"]
mod tests;
