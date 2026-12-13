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

    /// Clears hover state when the pointer leaves both the Dock trigger and
    /// the preview surface.
    pub fn dismiss(&mut self) {
        self.previews.hover_group(None);
    }
}
