// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window
// Copyright (C) 2026 Alessandro Ceccarelli

use std::time::Duration;

/// When a held key repeats. Wayland sends no repeat events: the client
/// repeats a held key itself at the rate the compositor announced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RepeatTiming {
    pub delay: Duration,
    pub interval: Duration,
}

/// `rate` is characters per second, `delay` milliseconds before the first
/// repeat. A rate of zero or less turns repeating off.
pub fn repeat_timing(rate: i32, delay: i32) -> Option<RepeatTiming> {
    if rate <= 0 {
        return None;
    }
    Some(RepeatTiming {
        delay: Duration::from_millis(delay.max(0) as u64),
        interval: Duration::from_millis((1000 / rate as u64).max(1)),
    })
}
