// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Recognizes desktop-item double-clicks without scheduling timers.

use std::time::{Duration, Instant};

const DEFAULT_DOUBLE_CLICK_INTERVAL: Duration = Duration::from_millis(400);
const DEFAULT_DOUBLE_CLICK_DISTANCE: f64 = 4.0;
const MIN_DOUBLE_CLICK_INTERVAL: Duration = Duration::from_millis(150);
const MAX_DOUBLE_CLICK_INTERVAL: Duration = Duration::from_millis(1_000);

#[derive(Debug, Clone)]
struct PreviousClick {
    item_id: String,
    x: f64,
    y: f64,
    at: Instant,
}

/// Tracks consecutive clicks on the same desktop item.
#[derive(Debug)]
pub(super) struct DesktopClickTracker {
    previous: Option<PreviousClick>,
    interval: Duration,
    distance: f64,
}

impl Default for DesktopClickTracker {
    fn default() -> Self {
        Self {
            previous: None,
            interval: DEFAULT_DOUBLE_CLICK_INTERVAL,
            distance: DEFAULT_DOUBLE_CLICK_DISTANCE,
        }
    }
}

impl DesktopClickTracker {
    /// Updates the accepted double-click interval, clamped to a usable range.
    pub(super) fn set_interval(&mut self, interval: Duration) {
        self.interval = interval.clamp(MIN_DOUBLE_CLICK_INTERVAL, MAX_DOUBLE_CLICK_INTERVAL);
        self.reset();
    }

    /// Returns the active double-click interval.
    pub(super) fn interval(&self) -> Duration {
        self.interval
    }

    /// Records a click and returns true when it completes a double-click.
    pub(super) fn record(&mut self, item_id: &str, x: f64, y: f64, now: Instant) -> bool {
        if !x.is_finite() || !y.is_finite() {
            self.reset();
            return false;
        }

        let is_double_click = self.previous.as_ref().is_some_and(|previous| {
            let dx = x - previous.x;
            let dy = y - previous.y;
            previous.item_id == item_id
                && now.saturating_duration_since(previous.at) <= self.interval
                && dx * dx + dy * dy <= self.distance * self.distance
        });

        if is_double_click {
            self.reset();
        } else {
            self.previous = Some(PreviousClick {
                item_id: item_id.to_owned(),
                x,
                y,
                at: now,
            });
        }

        is_double_click
    }

    /// Cancels a pending first click, for example when a window is clicked.
    pub(super) fn reset(&mut self) {
        self.previous = None;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/compositor/desktop_click_tracker_tests.rs"]
mod tests;
