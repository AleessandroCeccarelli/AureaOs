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

/// The recessed Dock favorite well has five user-configurable slots.
pub const MAX_QUICK_LAUNCH_ENTRIES: usize = 5;

impl QuickLaunch {
    pub fn entries(&self) -> &[QuickLaunchApp] {
        &self.entries
    }

    /// Replaces favorites from persisted desktop-entry IDs, keeping only valid unique entries.
    pub fn replace_from_desktop_entry_ids(
        &mut self,
        desktop_entry_ids: impl IntoIterator<Item = String>,
    ) {
        let mut entries = Vec::with_capacity(MAX_QUICK_LAUNCH_ENTRIES);
        for id in desktop_entry_ids {
            if entries.len() >= MAX_QUICK_LAUNCH_ENTRIES {
                break;
            }
            let app = if id == "aurea-terminal.desktop" {
                Some(QuickLaunchApp::Terminal)
            } else {
                QuickLaunchApp::installed(id)
            };
            if let Some(app) = app {
                if !entries.contains(&app) {
                    entries.push(app);
                }
            }
        }
        self.entries = entries;
    }

    /// Returns stable desktop-entry identifiers in the user's chosen order.
    pub fn desktop_entry_ids(&self) -> Vec<String> {
        self.entries
            .iter()
            .map(|entry| entry.desktop_entry_id().to_owned())
            .collect()
    }

    /// Replaces the application occupying a specific favorite slot.
    ///
    /// New favorites enter the Dock only through an explicit drop onto an
    /// existing slot; this preserves the five-slot layout and user intent.
    pub fn replace_slot(&mut self, index: usize, app: QuickLaunchApp) -> bool {
        if index >= self.entries.len() || self.entries.get(index) == Some(&app) {
            return false;
        }
        if self
            .entries
            .iter()
            .enumerate()
            .any(|(slot, entry)| slot != index && entry == &app)
        {
            return false;
        }
        self.entries[index] = app;
        true
    }

    /// Pins an entry once, appending it to the end of the launch area.
    ///
    /// Kept for restoring/importing an ordered favorites list. Interactive
    /// additions must use replace_slot so a user explicitly chooses what to replace.
    pub fn pin(&mut self, app: QuickLaunchApp) -> bool {
        if self.entries.contains(&app) || self.entries.len() >= MAX_QUICK_LAUNCH_ENTRIES {
            return false;
        }
        self.entries.push(app);
        true
    }

    /// Removes a pinned entry without affecting running application windows.
    pub fn unpin(&mut self, app: QuickLaunchApp) {
        self.entries.retain(|entry| entry != &app);
    }

    /// Moves an existing entry to a new bounded position.
    pub fn move_entry(&mut self, app: QuickLaunchApp, index: usize) -> bool {
        let Some(old_index) = self.entries.iter().position(|entry| entry == &app) else {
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
            // Start with Aurea Terminal as the only pinned application.
            // The five-slot capacity is independent of the current entry count;
            // unused positions remain empty until the user pins more apps.
            entries: vec![QuickLaunchApp::Terminal],
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/desktop/dock/quick_launch_tests.rs"]
mod tests;
