// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal notifications
// Copyright (C) 2026 Alessandro Ceccarelli

//! Measures how long each tab's command ran.

use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

/// Commands shorter than this never notify.
pub const DEFAULT_THRESHOLD: Duration = Duration::from_secs(10);

/// A finished command worth telling the user about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandReport {
    pub duration: Duration,
    pub exit_code: Option<i32>,
}

#[derive(Debug)]
pub struct LongCommandTracker<I> {
    threshold: Duration,
    started: HashMap<I, Instant>,
}

impl<I: Hash + Eq + Copy> LongCommandTracker<I> {
    pub fn new(threshold: Duration) -> Self {
        Self {
            threshold,
            started: HashMap::new(),
        }
    }

    pub fn command_started(&mut self, tab: I, now: Instant) {
        self.started.insert(tab, now);
    }

    /// A report when the command that just ended ran at least the threshold.
    pub fn command_finished(
        &mut self,
        tab: I,
        exit_code: Option<i32>,
        now: Instant,
    ) -> Option<CommandReport> {
        let started = self.started.remove(&tab)?;
        let duration = now.saturating_duration_since(started);
        (duration >= self.threshold).then_some(CommandReport {
            duration,
            exit_code,
        })
    }

    /// Forget a closed tab.
    pub fn forget(&mut self, tab: I) {
        self.started.remove(&tab);
    }
}

impl<I: Hash + Eq + Copy> Default for LongCommandTracker<I> {
    fn default() -> Self {
        Self::new(DEFAULT_THRESHOLD)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/notify_tracker_tests.rs"]
mod tests;
