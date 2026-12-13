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
    fn pointer_can_move_between_trigger_and_preview_without_dismissing() {
        use crate::desktop::dock::window_previews::{WindowPreviewPanelLayout, WindowPreviewRect};

        let apps = apps();
        let mut manager = DockPreviewManager::default();
        manager.hover_application(&apps, Some("org.aurea.terminal"));
        let layout = WindowPreviewPanelLayout::for_group((1280.0, 800.0), 720.0, 640.0, 2).unwrap();
        let trigger = WindowPreviewRect {
            x: 620.0,
            y: 730.0,
            width: 40.0,
            height: 40.0,
        };

        assert!(manager.update_pointer(
            (layout.bounds.x + 8.0, layout.bounds.y + 8.0),
            Some(&layout),
            trigger,
        ));
        assert!(manager.state().active_group().is_some());
        assert!(!manager.update_pointer((20.0, 20.0), Some(&layout), trigger));
        assert!(manager.state().active_group().is_none());
    }

    #[test]
    fn unknown_application_and_pointer_exit_clear_preview() {
        let apps = apps();
        let mut manager = DockPreviewManager::default();

        assert!(
            manager
                .hover_application(&apps, Some("org.aurea.terminal"))
                .is_some()
        );
        assert!(
            manager
                .hover_application(&apps, Some("org.unknown"))
                .is_none()
        );
        assert!(manager.state().active_group().is_none());

        assert!(
            manager
                .hover_application(&apps, Some("org.aurea.terminal"))
                .is_some()
        );
        manager.dismiss();
        assert!(manager.state().active_group().is_none());
    }
}
