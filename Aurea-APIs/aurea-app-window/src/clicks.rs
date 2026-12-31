// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window
// Copyright (C) 2026 Alessandro Ceccarelli

/// Longest gap between two clicks of one sequence, in milliseconds.
const MULTI_CLICK_INTERVAL_MS: u32 = 400;
/// Furthest the pointer may move between two clicks of one sequence, in
/// logical pixels.
const MULTI_CLICK_DISTANCE: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickCount {
    Single,
    Double,
    Triple,
}

/// Counts consecutive clicks at nearly the same place.
#[derive(Debug, Default)]
pub struct ClickTracker {
    last: Option<(u32, f64, f64, ClickCount)>,
}

impl ClickTracker {
    /// Registers a press at `time_ms` (the compositor's timestamp).
    pub fn press(&mut self, time_ms: u32, x: f64, y: f64) -> ClickCount {
        let count = match self.last {
            Some((time, last_x, last_y, count))
                if time_ms.wrapping_sub(time) <= MULTI_CLICK_INTERVAL_MS
                    && (x - last_x).abs() <= MULTI_CLICK_DISTANCE
                    && (y - last_y).abs() <= MULTI_CLICK_DISTANCE =>
            {
                match count {
                    ClickCount::Single => ClickCount::Double,
                    ClickCount::Double => ClickCount::Triple,
                    ClickCount::Triple => ClickCount::Single,
                }
            }
            _ => ClickCount::Single,
        };
        self.last = Some((time_ms, x, y, count));
        count
    }

    pub fn reset(&mut self) {
        self.last = None;
    }
}
