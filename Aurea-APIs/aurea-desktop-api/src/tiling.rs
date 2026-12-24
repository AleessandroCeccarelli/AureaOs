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
    settings: Arc<RwLock<Vec<WorkspaceTilingSettings>>>,
    revision: Arc<AtomicU64>,
    window_management: WindowManagementSettingsController,
}

impl Default for TilingSettingsController {
    fn default() -> Self {
        Self {
            settings: Arc::new(RwLock::new(vec![WorkspaceTilingSettings::default(); 4])),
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
        if !(100..=900).contains(&settings.master_ratio) || settings.gap > 128 {
            return false;
        }
        let mut current = self
            .settings
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if workspace >= current.len() {
            return false;
        }
        if current[workspace] == settings {
            return true;
        }
        current[workspace] = settings;
        self.revision.fetch_add(1, Ordering::Release);
        true
    }

    /// Returns an owned, lock-free-after-return snapshot of all workspace settings.
    pub fn snapshot(&self) -> Vec<WorkspaceTilingSettings> {
        self.settings
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Adds default settings and a matching automatic-tiling preference.
    pub fn append_workspace(&self) -> bool {
        let mut settings = self
            .settings
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if settings.len() >= 16 {
            return false;
        }
        settings.push(WorkspaceTilingSettings::default());
        self.window_management.append_workspace();
        self.revision.fetch_add(1, Ordering::Release);
        true
    }

    /// Removes the same workspace index from both shared preference stores.
    pub fn remove_workspace(&self, workspace: usize) -> bool {
        let mut settings = self
            .settings
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if workspace >= settings.len() || settings.len() <= 1 {
            return false;
        }
        if !self.window_management.remove_workspace(workspace) {
            return false;
        }
        settings.remove(workspace);
        self.revision.fetch_add(1, Ordering::Release);
        true
    }

    /// Monotonic revision used to avoid redundant compositor updates.
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }
}

/// Stable-ID keyed tiling preference persisted independently of workspace order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkspaceTilingPreference {
    pub workspace_id: u64,
    pub settings: WorkspaceTilingSettings,
    pub automatic_enabled: bool,
}

impl WorkspaceTilingPreference {
    pub fn new(
        workspace_id: u64,
        settings: WorkspaceTilingSettings,
        automatic_enabled: bool,
    ) -> Option<Self> {
        (workspace_id != 0 && (100..=900).contains(&settings.master_ratio) && settings.gap <= 128)
            .then_some(Self {
                workspace_id,
                settings,
                automatic_enabled,
            })
    }
}

#[cfg(test)]
#[path = "../tests/unit/tiling_tests.rs"]
mod tests;
