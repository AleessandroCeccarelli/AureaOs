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
#[path = "../../../tests/unit/desktop/dock/quick_launch_tests.rs"]
mod tests;
