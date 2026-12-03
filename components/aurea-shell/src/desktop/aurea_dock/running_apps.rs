// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Window records presented in the running-applications dock section.
//!
//! Records are populated by the compositor's window tracker; this module does
//! not fabricate application state or launch processes.

/// Stable compositor window identifier.
pub type DockWindowId = u64;

/// A window eligible for presentation in the dock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningApp {
    pub window_id: DockWindowId,
    pub app_id: String,
    pub title: String,
    pub focused: bool,
    pub minimized: bool,
}

/// Current running-window projection supplied by the compositor.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunningApps {
    windows: Vec<RunningApp>,
}

impl RunningApps {
    pub fn windows(&self) -> &[RunningApp] {
        &self.windows
    }

    pub fn focused_window(&self) -> Option<&RunningApp> {
        self.windows.iter().find(|window| window.focused)
    }

    /// Inserts or replaces a window using its compositor-owned identifier.
    pub fn upsert(&mut self, window: RunningApp) {
        if let Some(existing) = self
            .windows
            .iter_mut()
            .find(|item| item.window_id == window.window_id)
        {
            *existing = window;
        } else {
            self.windows.push(window);
        }
    }

    pub fn remove(&mut self, window_id: DockWindowId) -> bool {
        let previous_len = self.windows.len();
        self.windows.retain(|window| window.window_id != window_id);
        previous_len != self.windows.len()
    }

    /// Marks exactly one known window as focused.
    pub fn set_focused(&mut self, window_id: Option<DockWindowId>) -> bool {
        if window_id.is_some_and(|id| {
            !self.windows.iter().any(|window| window.window_id == id)
        }) {
            return false;
        }
        for window in &mut self.windows {
            window.focused = Some(window.window_id) == window_id;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(id: u64) -> RunningApp {
        RunningApp {
            window_id: id,
            app_id: "org.example.Editor".into(),
            title: format!("Document {id}"),
            focused: false,
            minimized: false,
        }
    }

    #[test]
    fn tracks_windows_and_focus_without_creating_fake_previews() {
        let mut apps = RunningApps::default();
        apps.upsert(window(7));
        apps.upsert(window(8));
        assert!(apps.set_focused(Some(8)));
        assert_eq!(apps.focused_window().unwrap().window_id, 8);
        assert!(apps.remove(7));
        assert_eq!(apps.windows().len(), 1);
    }

    #[test]
    fn unknown_window_cannot_be_focused() {
        let mut apps = RunningApps::default();
        assert!(!apps.set_focused(Some(99)));
    }
}
