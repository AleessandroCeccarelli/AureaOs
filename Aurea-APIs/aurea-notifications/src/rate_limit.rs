// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Notification Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! Sliding-window limit per producer, so one application cannot flood the desktop.

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

#[derive(Debug)]
pub struct RateLimiter {
    max: usize,
    window: Duration,
    hits: HashMap<String, VecDeque<Instant>>,
}

impl RateLimiter {
    pub fn new(max: usize, window: Duration) -> Self {
        Self {
            max: max.max(1),
            window,
            hits: HashMap::new(),
        }
    }

    /// Record an attempt by `key` at `now`; false when it exceeds the limit.
    pub fn allow(&mut self, key: &str, now: Instant) -> bool {
        let window = self.window;
        let hits = self.hits.entry(key.to_owned()).or_default();
        while hits
            .front()
            .is_some_and(|first| now.saturating_duration_since(*first) >= window)
        {
            hits.pop_front();
        }
        if hits.len() >= self.max {
            return false;
        }
        hits.push_back(now);
        true
    }
}

#[cfg(test)]
#[path = "../tests/unit/rate_limit_tests.rs"]
mod tests;
