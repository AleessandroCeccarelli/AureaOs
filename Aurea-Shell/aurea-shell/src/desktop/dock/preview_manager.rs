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

#[cfg(test)]
mod tests {
    use super::DockPreviewManager;
    use crate::desktop::dock::running_apps::{RunningApp, RunningApps};

    fn apps() -> RunningApps {
        let mut apps = RunningApps::default();
        apps.replace_snapshot([
            RunningApp {
                window_id: 21,
                app_id: "org.aurea.terminal".into(),
                title: "Terminal — principale".into(),
                workspace: 0,
                focused: true,
                minimized: false,
            },
            RunningApp {
                window_id: 22,
                app_id: "org.aurea.terminal".into(),
                title: "Terminal — log".into(),
                workspace: 1,
                focused: false,
                minimized: true,
            },
        ]);
        apps
    }

    #[test]
    fn hovering_application_requests_all_its_windows() {
        let apps = apps();
        let mut manager = DockPreviewManager::default();

        let request = manager
            .hover_application(&apps, Some("org.aurea.terminal"))
            .expect("running application should produce a preview request");

        assert_eq!(request.app_id, "org.aurea.terminal");
        assert_eq!(request.window_count, 2);
        assert_eq!(request.windows[0].window_id, 21);
        assert_eq!(request.windows[1].window_id, 22);
        assert!(request.windows[1].minimized);
    }

    #[test]
    fn unknown_application_and_pointer_exit_clear_preview() {
        let apps = apps();
        let mut manager = DockPreviewManager::default();

        assert!(manager
            .hover_application(&apps, Some("org.aurea.terminal"))
            .is_some());
        assert!(manager.hover_application(&apps, Some("org.unknown")).is_none());
        assert!(manager.state().active_group().is_none());

        assert!(manager
            .hover_application(&apps, Some("org.aurea.terminal"))
            .is_some());
        manager.dismiss();
        assert!(manager.state().active_group().is_none());
    }
}
