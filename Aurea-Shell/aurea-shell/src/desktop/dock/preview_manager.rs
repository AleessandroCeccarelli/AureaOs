// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates Dock hover targets and grouped window-preview requests.
//!
//! This manager owns preview interaction policy. Window metadata remains in
//! RunningApps and preview geometry/content remain separate presentation data.

use super::{
    running_apps::RunningApps,
    window_previews::{WindowPreviewGroupRequest, WindowPreviews},
};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DockPreviewManager {
    previews: WindowPreviews,
}

impl DockPreviewManager {
    pub fn state(&self) -> &WindowPreviews {
        &self.previews
    }

    pub fn state_mut(&mut self) -> &mut WindowPreviews {
        &mut self.previews
    }

    /// Resolves an application hover against the current authoritative window
    /// snapshot. None clears the active group and stale application IDs vanish.
    pub fn hover_application(
        &mut self,
        running_apps: &RunningApps,
        app_id: Option<&str>,
    ) -> Option<WindowPreviewGroupRequest> {
        let group = app_id.and_then(|app_id| {
            running_apps
                .groups()
                .into_iter()
                .find(|group| group.app_id == app_id)
        });
        self.previews.hover_group(group.as_ref())
    }

    /// Keeps the active preview while the pointer moves from its Dock
    /// application button into the preview panel. Returns whether the current
    /// preview remains active after evaluating the pointer position.
    pub fn update_pointer(
        &mut self,
        point: (f32, f32),
        panel: Option<&super::window_previews::WindowPreviewPanelLayout>,
        trigger: super::window_previews::WindowPreviewRect,
    ) -> bool {
        let remains_inside = panel.is_some_and(|panel| panel.contains_pointer(point, trigger))
            || trigger.contains(point);
        if !remains_inside {
            self.dismiss();
        }
        remains_inside && self.previews.active_group().is_some()
    }

    /// Clears hover state when the pointer leaves both the Dock trigger and
    /// the preview surface.
    pub fn dismiss(&mut self) {
        self.previews.hover_group(None);
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/desktop/dock/preview_manager_tests.rs"]
mod tests;
