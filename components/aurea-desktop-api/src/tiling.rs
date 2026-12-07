// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared, validated window-tiling preferences between Shell and compositor.

use std::sync::{
    Arc, RwLock,
    atomic::{AtomicU64, Ordering},
};

use crate::window_management::WindowManagementSettingsController;

/// Workspace tiling policy selected by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TilingMode {
    Automatic,
    Manual,
    Stacking,
    #[default]
    Floating,
}

/// Direction used by the primary split in manual mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TilingAxis {
    #[default]
    Horizontal,
    Vertical,
}

/// Preferences for one virtual workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkspaceTilingSettings {
    pub mode: TilingMode,
    pub axis: TilingAxis,
    /// Primary split in thousandths; accepted range is 100..=900.
    pub master_ratio: u16,
    /// Gap in logical pixels; accepted range is 0..=128.
    pub gap: u16,
}

impl Default for WorkspaceTilingSettings {
    fn default() -> Self {
        Self {
            mode: TilingMode::Floating,
            axis: TilingAxis::Horizontal,
            master_ratio: 500,
            gap: 8,
        }
    }
}

impl WorkspaceTilingSettings {
    /// Validates user-supplied settings without silently changing their intent.
    pub fn new(mode: TilingMode, axis: TilingAxis, master_ratio: u16, gap: u16) -> Option<Self> {
        if !(100..=900).contains(&master_ratio) || gap > 128 {
            return None;
        }
        Some(Self {
            mode,
            axis,
            master_ratio,
            gap,
        })
    }
}

/// Shared live preference store sampled by the compositor event loop.
#[derive(Debug, Clone)]
pub struct TilingSettingsController {
    settings: Arc<RwLock<[WorkspaceTilingSettings; 4]>>,
    revision: Arc<AtomicU64>,
    window_management: WindowManagementSettingsController,
}

impl Default for TilingSettingsController {
    fn default() -> Self {
        Self {
            settings: Arc::new(RwLock::new([WorkspaceTilingSettings::default(); 4])),
            revision: Arc::new(AtomicU64::new(0)),
            window_management: WindowManagementSettingsController::default(),
        }
    }
}

impl TilingSettingsController {
    /// Returns the independent Snap and per-workspace automatic-Tiling settings.
    pub fn window_management(&self) -> WindowManagementSettingsController {
        self.window_management.clone()
    }

    /// Replaces the preferences for one workspace.
    pub fn set_workspace(&self, workspace: usize, settings: WorkspaceTilingSettings) -> bool {
        if workspace >= 4 || !(100..=900).contains(&settings.master_ratio) || settings.gap > 128 {
            return false;
        }
        let mut current = self
            .settings
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if current[workspace] == settings {
            return true;
        }
        current[workspace] = settings;
        self.revision.fetch_add(1, Ordering::Release);
        true
    }

    /// Returns an owned, lock-free-after-return snapshot of all workspace settings.
    pub fn snapshot(&self) -> [WorkspaceTilingSettings; 4] {
        *self
            .settings
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Monotonic revision used to avoid redundant compositor updates.
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_validate_ratio_gap_and_workspace() {
        assert!(
            WorkspaceTilingSettings::new(TilingMode::Manual, TilingAxis::Vertical, 650, 12)
                .is_some()
        );
        assert!(
            WorkspaceTilingSettings::new(TilingMode::Manual, TilingAxis::Vertical, 99, 12)
                .is_none()
        );
        assert!(
            WorkspaceTilingSettings::new(TilingMode::Manual, TilingAxis::Vertical, 901, 12)
                .is_none()
        );
        assert!(
            WorkspaceTilingSettings::new(TilingMode::Manual, TilingAxis::Vertical, 650, 129)
                .is_none()
        );
        let controller = TilingSettingsController::default();
        assert!(!controller.set_workspace(4, WorkspaceTilingSettings::default()));
    }

    #[test]
    fn controller_publishes_only_changed_preferences() {
        let controller = TilingSettingsController::default();
        let initial = controller.revision();
        let settings =
            WorkspaceTilingSettings::new(TilingMode::Automatic, TilingAxis::Horizontal, 600, 10)
                .unwrap();
        assert!(controller.set_workspace(0, settings));
        assert_eq!(controller.revision(), initial + 1);
        assert_eq!(controller.snapshot()[0], settings);
        assert!(controller.set_workspace(0, settings));
        assert_eq!(controller.revision(), initial + 1);
    }
}
