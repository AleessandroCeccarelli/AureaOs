// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window
// Copyright (C) 2026 Alessandro Ceccarelli

/// One scroll gesture: the precise distance and the wheel steps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollDelta {
    /// Logical pixels; positive scrolls the content up (towards the end).
    pub pixels: f64,
    /// Wheel detents in 1/120 steps; zero for a touchpad.
    pub value120: i32,
}

/// Groups the axis events of one `wl_pointer.frame` into a single scroll.
/// Compositors older than `wl_pointer` v8 only send the legacy discrete
/// count, which is converted to the same 1/120 unit.
#[derive(Debug, Default)]
pub struct ScrollAccumulator {
    pixels: f64,
    value120: i32,
    discrete: i32,
    touched: bool,
}

impl ScrollAccumulator {
    pub fn push_pixels(&mut self, value: f64) {
        self.pixels += value;
        self.touched = true;
    }

    pub fn push_value120(&mut self, value: i32) {
        self.value120 = self.value120.saturating_add(value);
        self.touched = true;
    }

    pub fn push_discrete(&mut self, steps: i32) {
        self.discrete = self.discrete.saturating_add(steps);
        self.touched = true;
    }

    /// The gesture so far, or `None` when nothing came in.
    pub fn take(&mut self) -> Option<ScrollDelta> {
        if !std::mem::take(&mut self.touched) {
            return None;
        }
        let value120 = if self.value120 != 0 {
            self.value120
        } else {
            self.discrete.saturating_mul(120)
        };
        let delta = ScrollDelta {
            pixels: std::mem::take(&mut self.pixels),
            value120,
        };
        self.value120 = 0;
        self.discrete = 0;
        Some(delta)
    }
}
