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

    /// Atomically replaces the Dock projection with the compositor's latest
    /// authoritative window snapshot. The compositor owns lifecycle and focus.
    /// Duplicate IDs are ignored after their first occurrence.
    pub fn replace_snapshot(&mut self, windows: impl IntoIterator<Item = RunningApp>) -> bool {
        let mut snapshot = Vec::new();
        for window in windows {
            if snapshot
                .iter()
                .any(|existing: &RunningApp| existing.window_id == window.window_id)
            {
                continue;
            }
            snapshot.push(window);
        }
        if self.windows == snapshot {
            return false;
        }
        self.windows = snapshot;
        true
    }

    /// Updates the minimized state of a known compositor window.
    pub fn set_minimized(&mut self, window_id: DockWindowId, minimized: bool) -> bool {
        let Some(window) = self
            .windows
            .iter_mut()
            .find(|window| window.window_id == window_id)
        else {
            return false;
        };
        if window.minimized == minimized {
            return false;
        }
        window.minimized = minimized;
        true
    }

    /// Marks exactly one known window as focused.
    pub fn set_focused(&mut self, window_id: Option<DockWindowId>) -> bool {
        if window_id.is_some_and(|id| !self.windows.iter().any(|window| window.window_id == id)) {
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
    use super::{RunningApp, RunningApps};

    fn window(id: u64, title: &str) -> RunningApp {
        RunningApp {
            window_id: id,
            app_id: format!("org.aureaos.test{id}"),
            title: title.to_owned(),
            focused: false,
            minimized: false,
        }
    }

    #[test]
    fn snapshot_removes_closed_windows_and_preserves_compositor_order() {
        let mut apps = RunningApps::default();
        apps.upsert(window(1, "one"));
        apps.upsert(window(2, "two"));
        assert!(apps.replace_snapshot([window(2, "two"), window(3, "three")]));
        assert_eq!(
            apps.windows()
                .iter()
                .map(|item| item.window_id)
                .collect::<Vec<_>>(),
            vec![2, 3]
        );
        assert!(!apps.replace_snapshot([window(2, "two"), window(3, "three")]));
    }

    #[test]
    fn snapshot_deduplicates_compositor_window_ids() {
        let mut apps = RunningApps::default();
        assert!(apps.replace_snapshot([window(7, "first"), window(7, "duplicate")]));
        assert_eq!(apps.windows().len(), 1);
        assert_eq!(apps.windows()[0].title, "first");
    }

    #[test]
    fn minimized_state_changes_only_for_known_windows() {
        let mut apps = RunningApps::default();
        apps.upsert(window(4, "four"));
        assert!(apps.set_minimized(4, true));
        assert!(apps.windows()[0].minimized);
        assert!(!apps.set_minimized(4, true));
        assert!(!apps.set_minimized(9, true));
    }
}
