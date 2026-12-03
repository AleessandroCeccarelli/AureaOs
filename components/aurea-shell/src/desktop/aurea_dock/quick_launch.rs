// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pinned quick-launch entries and their ordering.

use super::sections::QuickLaunchApp;
use aurea_human_interfaces::SymbolName;

/// User-configurable quick-launch collection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickLaunch {
    entries: Vec<QuickLaunchApp>,
}

impl QuickLaunchApp {
    /// Fluent artwork exposed through the shared Linux-friendly symbol catalog.
    pub const fn symbol(self) -> SymbolName {
        match self {
            Self::Store => SymbolName::AppStore,
            Self::FileManager => SymbolName::Folder,
            Self::Browser => SymbolName::Globe,
            Self::Mail => SymbolName::Mail,
        }
    }
}

impl QuickLaunch {
    pub fn entries(&self) -> &[QuickLaunchApp] {
        &self.entries
    }

    /// Pins an entry once, appending it to the end of the launch area.
    pub fn pin(&mut self, app: QuickLaunchApp) {
        if !self.entries.contains(&app) {
            self.entries.push(app);
        }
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
            entries: vec![
                QuickLaunchApp::Store,
                QuickLaunchApp::FileManager,
                QuickLaunchApp::Browser,
                QuickLaunchApp::Mail,
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_initial_dock_order_and_avoid_duplicates() {
        let mut quick_launch = QuickLaunch::default();
        assert_eq!(quick_launch.entries().len(), 4);
        quick_launch.pin(QuickLaunchApp::Browser);
        assert_eq!(quick_launch.entries().len(), 4);
    }

    #[test]
    fn launch_entries_use_shared_semantic_symbols() {
        assert_eq!(
            QuickLaunchApp::Store.symbol(),
            aurea_human_interfaces::SymbolName::AppStore
        );
        assert_eq!(
            QuickLaunchApp::FileManager.symbol(),
            aurea_human_interfaces::SymbolName::Folder
        );
        assert_eq!(
            QuickLaunchApp::Browser.symbol(),
            aurea_human_interfaces::SymbolName::Globe
        );
        assert_eq!(
            QuickLaunchApp::Mail.symbol(),
            aurea_human_interfaces::SymbolName::Mail
        );
    }

    #[test]
    fn entries_can_be_reordered_and_unpinned() {
        let mut quick_launch = QuickLaunch::default();
        assert!(quick_launch.move_entry(QuickLaunchApp::Mail, 0));
        assert_eq!(quick_launch.entries()[0], QuickLaunchApp::Mail);
        quick_launch.unpin(QuickLaunchApp::Store);
        assert!(!quick_launch.entries().contains(&QuickLaunchApp::Store));
    }
}
