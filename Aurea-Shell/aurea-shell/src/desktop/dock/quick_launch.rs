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
            // Aurea Terminal is part of the base AureaOS image and is the
            // only application guaranteed to be installed in the initial Dock.
            // Other first-party entries remain opt-in until their applications
            // are shipped and have a real launch service.
            entries: vec![QuickLaunchApp::Terminal],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_QUICK_LAUNCH_ENTRIES, QuickLaunch, QuickLaunchApp};

    #[test]
    fn default_pins_only_the_preinstalled_aurea_terminal() {
        assert_eq!(
            QuickLaunch::default().entries(),
            &[QuickLaunchApp::Terminal]
        );
    }

    #[test]
    fn favorites_are_unique_and_limited_to_four_slots() {
        let mut favorites = QuickLaunch::default();
        assert!(!favorites.pin(QuickLaunchApp::Terminal));
        assert!(favorites.pin(QuickLaunchApp::Store));
        assert!(!favorites.pin(QuickLaunchApp::Store));
        assert!(favorites.pin(QuickLaunchApp::FileManager));
        assert!(favorites.pin(QuickLaunchApp::Browser));
        assert!(!favorites.pin(QuickLaunchApp::Mail));
        assert_eq!(favorites.entries().len(), MAX_QUICK_LAUNCH_ENTRIES);
    }

    #[test]
    fn repeated_pin_unpin_and_reorder_never_exceed_capacity_or_duplicate_entries() {
        let mut favorites = QuickLaunch::default();
        let candidates = [
            QuickLaunchApp::Terminal,
            QuickLaunchApp::Store,
            QuickLaunchApp::FileManager,
            QuickLaunchApp::Browser,
            QuickLaunchApp::Mail,
        ];

        for step in 0..50_000_usize {
            let app = candidates[step % candidates.len()];
            match step % 3 {
                0 => {
                    let _ = favorites.pin(app);
                }
                1 => favorites.unpin(app),
                _ => {
                    let _ = favorites.move_entry(app, step);
                }
            }

            assert!(favorites.entries().len() <= MAX_QUICK_LAUNCH_ENTRIES);
            for (index, entry) in favorites.entries().iter().enumerate() {
                assert!(!favorites.entries()[index + 1..].contains(entry));
            }
        }
    }

    #[test]
    fn removing_a_favorite_does_not_change_other_entries() {
        let mut favorites = QuickLaunch::default();
        favorites.pin(QuickLaunchApp::Store);
        favorites.pin(QuickLaunchApp::Mail);
        favorites.unpin(QuickLaunchApp::Store);
        assert_eq!(
            favorites.entries(),
            &[QuickLaunchApp::Terminal, QuickLaunchApp::Mail]
        );
    }
}
