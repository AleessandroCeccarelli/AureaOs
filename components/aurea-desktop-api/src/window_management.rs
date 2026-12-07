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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowManagementPreferences {
    pub snap_enabled: bool,
    pub automatic_tiling_enabled: [bool; 4],
}

impl Default for WindowManagementPreferences {
    fn default() -> Self {
        Self {
            snap_enabled: true,
            automatic_tiling_enabled: [false; 4],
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
        *self
            .preferences
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Enables or disables explicit Snap placement without changing Tiling.
    pub fn set_snap_enabled(&self, enabled: bool) {
        self.update(|preferences| preferences.snap_enabled = enabled);
    }

    /// Enables or disables automatic Tiling without changing Snap or the
    /// selected per-workspace tiling layout.
    pub fn set_automatic_tiling_enabled(&self, workspace: usize, enabled: bool) -> bool {
        if workspace >= 4 {
            return false;
        }
        self.update(|preferences| preferences.automatic_tiling_enabled[workspace] = enabled);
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
        let previous = *current;
        change(&mut current);
        if *current != previous {
            self.revision.fetch_add(1, Ordering::Release);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snap_and_tiling_have_independent_defaults() {
        let controller = WindowManagementSettingsController::default();
        assert_eq!(
            controller.snapshot(),
            WindowManagementPreferences {
                snap_enabled: true,
                automatic_tiling_enabled: [false; 4],
            }
        );
    }

    #[test]
    fn changing_snap_does_not_change_automatic_tiling() {
        let controller = WindowManagementSettingsController::default();
        controller.set_snap_enabled(false);
        assert_eq!(
            controller.snapshot(),
            WindowManagementPreferences {
                snap_enabled: false,
                automatic_tiling_enabled: [false; 4],
            }
        );
    }

    #[test]
    fn changing_tiling_does_not_change_snap() {
        let controller = WindowManagementSettingsController::default();
        assert!(controller.set_automatic_tiling_enabled(0, true));
        assert_eq!(
            controller.snapshot(),
            WindowManagementPreferences {
                snap_enabled: true,
                automatic_tiling_enabled: [true, false, false, false],
            }
        );
    }

    #[test]
    fn revision_changes_only_when_a_preference_changes() {
        let controller = WindowManagementSettingsController::default();
        assert_eq!(controller.revision(), 0);
        controller.set_snap_enabled(true);
        assert_eq!(controller.revision(), 0);
        controller.set_snap_enabled(false);
        assert_eq!(controller.revision(), 1);
        assert!(controller.set_automatic_tiling_enabled(0, true));
        assert_eq!(controller.revision(), 2);
        assert!(!controller.set_automatic_tiling_enabled(4, true));
    }
}
