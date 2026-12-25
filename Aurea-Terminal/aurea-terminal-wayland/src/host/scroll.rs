// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Groups the axis events of one `wl_pointer.frame` into a single scroll.
//!
//! The view takes the precise pixel distance plus the wheel detents in
//! 1/120 steps. Compositors older than `wl_pointer` v8 only send the
//! legacy discrete count, which is converted to the same 1/120 unit.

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

    /// The accumulated `(pixels, value120)`, or `None` when nothing came in.
    pub fn take(&mut self) -> Option<(f64, i32)> {
        if !std::mem::take(&mut self.touched) {
            return None;
        }
        let value120 = if self.value120 != 0 {
            self.value120
        } else {
            self.discrete.saturating_mul(120)
        };
        let pixels = std::mem::take(&mut self.pixels);
        self.value120 = 0;
        self.discrete = 0;
        Some((pixels, value120))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/host_scroll_tests.rs"]
mod tests;
