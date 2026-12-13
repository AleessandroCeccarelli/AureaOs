// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pinned quick-launch entries and their ordering.

use super::sections::QuickLaunchApp;

/// User-configurable quick-launch collection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickLaunch {
    entries: Vec<QuickLaunchApp>,
}

/// The favorite container has four slots; only installed, launchable apps may be pinned.
pub const MAX_QUICK_LAUNCH_ENTRIES: usize = 4;

impl QuickLaunch {
    pub fn entries(&self) -> &[QuickLaunchApp] {
        &self.entries
    }

    /// Pins an entry once, appending it to the end of the launch area.
    pub fn pin(&mut self, app: QuickLaunchApp) -> bool {
        if self.entries.contains(&app) || self.entries.len() >= MAX_QUICK_LAUNCH_ENTRIES {
            return false;
        }
        self.entries.push(app);
        true
    }

    /// Removes a pinned entry without affecting running application windows.
    pub fn unpin(&mut self, app: QuickLaunchApp) {
        self.entries.retain(|entry| *entry != app);
    }

    /// Moves an existing entry to a new bounded position.
    pub fn move_entry(&mut self, app: QuickLaunchApp, index: usize) -> bool {
        let Some(old_index) = self.entries.iter().position(|entry| *entry == app) else {
            return false;
        };
        let entry = self.entries.remove(old_index);
        let target = index.min(self.entries.len());
        self.entries.insert(target, entry);
        true
    }
}

impl Default for QuickLaunch {
    fn default() -> Self {
        Self {
            // Do not display phantom favorites for applications that are not
            // installed and launchable in the current AureaOS image.
            entries: Vec::new(),
        }
    }
}


#[cfg(test)]
mod tests {
    use super::{QuickLaunch, QuickLaunchApp, MAX_QUICK_LAUNCH_ENTRIES};

    #[test]
    fn default_has_no_phantom_applications() {
        assert!(QuickLaunch::default().entries().is_empty());
    }

    #[test]
    fn favorites_are_unique_and_limited_to_four_slots() {
        let mut favorites = QuickLaunch::default();
        assert!(favorites.pin(QuickLaunchApp::Store));
        assert!(!favorites.pin(QuickLaunchApp::Store));
        assert!(favorites.pin(QuickLaunchApp::FileManager));
        assert!(favorites.pin(QuickLaunchApp::Browser));
        assert!(favorites.pin(QuickLaunchApp::Mail));
        assert!(!favorites.pin(QuickLaunchApp::Store));
        assert_eq!(favorites.entries().len(), MAX_QUICK_LAUNCH_ENTRIES);
    }

    #[test]
    fn removing_a_favorite_does_not_change_other_entries() {
        let mut favorites = QuickLaunch::default();
        favorites.pin(QuickLaunchApp::Store);
        favorites.pin(QuickLaunchApp::Mail);
        favorites.unpin(QuickLaunchApp::Store);
        assert_eq!(favorites.entries(), &[QuickLaunchApp::Mail]);
    }
}
