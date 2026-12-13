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
    pub workspace: usize,
    pub focused: bool,
    pub minimized: bool,
}

/// A set of windows belonging to one application button in the Dock.
///
/// The group preserves compositor order and never merges unrelated windows
/// whose app_id is empty; those receive a window-scoped identity instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningAppGroup {
    pub app_id: String,
    pub windows: Vec<RunningApp>,
}

impl RunningAppGroup {
    pub fn window_count(&self) -> usize {
        self.windows.len()
    }

    pub fn focused_window(&self) -> Option<&RunningApp> {
        self.windows.iter().find(|window| window.focused)
    }

}

/// Current running-window projection supplied by the compositor.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunningApps {
    windows: Vec<RunningApp>,
}

impl RunningApps {
    /// Returns one Dock button per application, preserving first-seen app order.
    /// Windows with an empty app_id remain separate instead of being grouped
    /// under an ambiguous empty identity.
    pub fn groups(&self) -> Vec<RunningAppGroup> {
        let mut groups: Vec<RunningAppGroup> = Vec::new();
        for window in &self.windows {
            if window.app_id.is_empty() {
                groups.push(RunningAppGroup {
                    app_id: format!("window:{}", window.window_id),
                    windows: vec![window.clone()],
                });
                continue;
            }
            if let Some(group) = groups
                .iter_mut()
                .find(|group| group.app_id == window.app_id)
            {
                group.windows.push(window.clone());
            } else {
                groups.push(RunningAppGroup {
                    app_id: window.app_id.clone(),
                    windows: vec![window.clone()],
                });
            }
        }
        groups
    }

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
            workspace: 0,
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
    fn groups_windows_by_application_without_losing_window_order() {
        let mut apps = RunningApps::default();
        let mut first = window(1, "one");
        first.app_id = "org.example.browser".into();
        let mut other = window(2, "other app");
        other.app_id = "org.example.editor".into();
        let mut second = window(3, "two");
        second.app_id = "org.example.browser".into();
        apps.replace_snapshot([first, other, second]);

        let groups = apps.groups();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].app_id, "org.example.browser");
        assert_eq!(groups[0].window_count(), 2);
        assert_eq!(
            groups[0]
                .windows
                .iter()
                .map(|w| w.window_id)
                .collect::<Vec<_>>(),
            vec![1, 3]
        );
        assert_eq!(groups[1].app_id, "org.example.editor");
    }

    #[test]
    fn empty_application_ids_are_not_merged() {
        let mut apps = RunningApps::default();
        let mut first = window(1, "one");
        first.app_id.clear();
        let mut second = window(2, "two");
        second.app_id.clear();
        apps.replace_snapshot([first, second]);
        assert_eq!(apps.groups().len(), 2);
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
