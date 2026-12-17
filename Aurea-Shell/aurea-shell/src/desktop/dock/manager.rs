// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Public state manager for the AureaOS dock.

use super::{
    launcher_mark::LauncherMark, preview_manager::DockPreviewManager, quick_launch::QuickLaunch,
    quick_settings::QuickSettings, running_apps::RunningApps, service_overflow::ServiceOverflow,
    system_status::SystemStatus, visibility, window_previews::WindowPreviews,
};

/// User-selected dock visibility behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DockMode {
    /// Hide the dock while a window is fullscreen; otherwise keep it visible.
    #[default]
    Intelligent,
    /// Keep the dock visible, including above fullscreen windows.
    AlwaysVisible,
    /// Hide the dock until the pointer or keyboard explicitly reveals it.
    AutoHide,
}

/// Selects which outputs receive an independent Dock surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DockDisplayScope {
    /// Show the Dock only on the primary output.
    #[default]
    PrimaryDisplay,
    /// Show one independent Dock on every connected output.
    AllDisplays,
}

/// Owns the user's Dock preferences and keyboard reveal state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockManager {
    mode: DockMode,
    display_scope: DockDisplayScope,
    window_previews_enabled: bool,
    keyboard_revealed: bool,
    launcher_mark: LauncherMark,
    quick_launch: QuickLaunch,
    running_apps: RunningApps,
    preview_manager: DockPreviewManager,
    system_status: SystemStatus,
    quick_settings: QuickSettings,
    service_overflow: ServiceOverflow,
}

impl DockManager {
    pub fn launcher_mark(&self) -> &LauncherMark {
        &self.launcher_mark
    }

    pub fn launcher_mark_mut(&mut self) -> &mut LauncherMark {
        &mut self.launcher_mark
    }

    pub fn quick_launch(&self) -> &QuickLaunch {
        &self.quick_launch
    }

    pub fn quick_launch_mut(&mut self) -> &mut QuickLaunch {
        &mut self.quick_launch
    }

    pub fn running_apps(&self) -> &RunningApps {
        &self.running_apps
    }

    pub fn running_apps_mut(&mut self) -> &mut RunningApps {
        &mut self.running_apps
    }

    /// Replaces the visible running-window projection with an authoritative
    /// compositor snapshot, removing entries for windows that have closed.
    pub fn sync_running_apps(
        &mut self,
        windows: impl IntoIterator<Item = super::running_apps::RunningApp>,
    ) -> bool {
        self.running_apps.replace_snapshot(windows)
    }

    pub fn window_previews(&self) -> &WindowPreviews {
        self.preview_manager.state()
    }

    pub fn window_previews_mut(&mut self) -> &mut WindowPreviews {
        self.preview_manager.state_mut()
    }

    pub fn preview_manager(&self) -> &DockPreviewManager {
        &self.preview_manager
    }

    pub fn preview_manager_mut(&mut self) -> &mut DockPreviewManager {
        &mut self.preview_manager
    }

    /// Updates the grouped preview request for a running application button.
    ///
    /// Passing None clears the preview. Unknown application IDs also clear it,
    /// preventing a stale preview from surviving after a window closes.
    pub fn hover_running_application(
        &mut self,
        app_id: Option<&str>,
    ) -> Option<super::window_previews::WindowPreviewGroupRequest> {
        self.preview_manager
            .hover_application(&self.running_apps, app_id)
    }

    pub fn system_status(&self) -> &SystemStatus {
        &self.system_status
    }

    pub fn system_status_mut(&mut self) -> &mut SystemStatus {
        &mut self.system_status
    }

    pub fn quick_settings(&self) -> &QuickSettings {
        &self.quick_settings
    }

    pub fn quick_settings_mut(&mut self) -> &mut QuickSettings {
        &mut self.quick_settings
    }

    pub fn service_overflow(&self) -> &ServiceOverflow {
        &self.service_overflow
    }

    pub fn service_overflow_mut(&mut self) -> &mut ServiceOverflow {
        &mut self.service_overflow
    }

    pub fn mode(&self) -> DockMode {
        self.mode
    }

    pub fn display_scope(&self) -> DockDisplayScope {
        self.display_scope
    }

    pub fn set_display_scope(&mut self, scope: DockDisplayScope) {
        self.display_scope = scope;
    }

    pub fn window_previews_enabled(&self) -> bool {
        self.window_previews_enabled
    }

    pub fn set_window_previews_enabled(&mut self, enabled: bool) {
        self.window_previews_enabled = enabled;
        if !enabled {
            self.preview_manager.dismiss();
        }
    }

    pub fn set_mode(&mut self, mode: DockMode) {
        self.mode = mode;
        if mode != DockMode::AutoHide {
            self.keyboard_revealed = false;
        }
    }

    pub fn reveal_for_keyboard(&mut self, revealed: bool) {
        self.keyboard_revealed = revealed;
    }

    /// Compatibility helper for a normal, non-fullscreen desktop layout.
    pub fn is_visible(&self, pointer_at_screen_edge: bool, pointer_over_dock: bool) -> bool {
        self.is_visible_for_layout(false, pointer_at_screen_edge, pointer_over_dock)
    }

    /// Resolves visibility for the active layout and pointer state.
    pub fn is_visible_for_layout(
        &self,
        fullscreen_window: bool,
        pointer_at_screen_edge: bool,
        pointer_over_dock: bool,
    ) -> bool {
        visibility::is_visible(
            self.mode,
            self.keyboard_revealed,
            fullscreen_window,
            pointer_at_screen_edge,
            pointer_over_dock,
        )
    }
}


impl Default for DockManager {
    fn default() -> Self {
        Self {
            mode: DockMode::default(),
            display_scope: DockDisplayScope::default(),
            window_previews_enabled: true,
            keyboard_revealed: false,
            launcher_mark: LauncherMark::default(),
            quick_launch: QuickLaunch::default(),
            running_apps: RunningApps::default(),
            preview_manager: DockPreviewManager::default(),
            system_status: SystemStatus::default(),
            quick_settings: QuickSettings::default(),
            service_overflow: ServiceOverflow::default(),
        }
    }
}
