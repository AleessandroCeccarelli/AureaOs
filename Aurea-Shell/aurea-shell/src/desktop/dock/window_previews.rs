// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Window-preview selection and compositor capture contract.
//!
//! Pixel buffers remain compositor-owned. The dock stores only the requested
//! window and presentation policy, never placeholder thumbnail content.

use super::running_apps::{DockWindowId, RunningAppGroup};

/// Preview behavior selected by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WindowPreviewMode {
    #[default]
    Hover,
    Disabled,
}

/// A request to show the live compositor preview for one window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowPreviewRequest {
    pub window_id: DockWindowId,
    pub mode: WindowPreviewMode,
}

/// One window entry in an application's grouped preview strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowPreviewItem {
    pub window_id: DockWindowId,
    pub title: String,
    pub workspace: usize,
    pub focused: bool,
    pub minimized: bool,
}

/// One hover request for every window belonging to the hovered application.
/// Pixel content remains compositor-owned and is resolved by window_id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowPreviewGroupRequest {
    pub app_id: String,
    pub window_count: usize,
    pub windows: Vec<WindowPreviewItem>,
}

/// Tracks the currently requested preview target.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WindowPreviews {
    mode: WindowPreviewMode,
    hovered_window: Option<DockWindowId>,
    hovered_group: Option<WindowPreviewGroupRequest>,
}

impl WindowPreviews {
    pub const fn mode(&self) -> WindowPreviewMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: WindowPreviewMode) {
        self.mode = mode;
        if mode == WindowPreviewMode::Disabled {
            self.hovered_window = None;
            self.hovered_group = None;
        }
    }

    pub fn hover(&mut self, window_id: Option<DockWindowId>) -> Option<WindowPreviewRequest> {
        self.hovered_window = if self.mode == WindowPreviewMode::Hover {
            window_id
        } else {
            None
        };
        self.hovered_window.map(|window_id| WindowPreviewRequest {
            window_id,
            mode: self.mode,
        })
    }

    pub const fn active_window(&self) -> Option<DockWindowId> {
        self.hovered_window
    }

    /// Requests all current windows for one hovered application button.
    /// The order is inherited from the authoritative compositor snapshot.
    pub fn hover_group(
        &mut self,
        group: Option<&RunningAppGroup>,
    ) -> Option<WindowPreviewGroupRequest> {
        self.hovered_window = None;
        self.hovered_group = if self.mode == WindowPreviewMode::Hover {
            group.map(|group| WindowPreviewGroupRequest {
                app_id: group.app_id.clone(),
                window_count: group.windows.len(),
                windows: group
                    .windows
                    .iter()
                    .map(|window| WindowPreviewItem {
                        window_id: window.window_id,
                        title: window.title.clone(),
                        workspace: window.workspace,
                        focused: window.focused,
                        minimized: window.minimized,
                    })
                    .collect(),
            })
        } else {
            None
        };
        self.hovered_group.clone()
    }

    pub fn active_group(&self) -> Option<&WindowPreviewGroupRequest> {
        self.hovered_group.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::{WindowPreviewMode, WindowPreviews};
    use crate::desktop::dock::running_apps::{RunningApp, RunningAppGroup};

    #[test]
    fn hover_group_exposes_every_window_and_preserves_metadata() {
        let group = RunningAppGroup {
            app_id: "org.example.browser".into(),
            windows: vec![
                RunningApp {
                    window_id: 10,
                    app_id: "org.example.browser".into(),
                    title: "First".into(),
                    workspace: 0,
                    focused: true,
                    minimized: false,
                },
                RunningApp {
                    window_id: 11,
                    app_id: "org.example.browser".into(),
                    title: "Second".into(),
                    workspace: 2,
                    focused: false,
                    minimized: true,
                },
            ],
        };
        let mut previews = WindowPreviews::default();
        let request = previews.hover_group(Some(&group)).unwrap();
        assert_eq!(request.window_count, 2);
        assert_eq!(request.windows[1].window_id, 11);
        assert_eq!(request.windows[1].workspace, 2);
        assert!(request.windows[1].minimized);
    }

    #[test]
    fn disabled_previews_never_return_a_group_request() {
        let mut previews = WindowPreviews::default();
        previews.set_mode(WindowPreviewMode::Disabled);
        assert!(previews.hover_group(None).is_none());
        assert!(previews.active_group().is_none());
    }
}
