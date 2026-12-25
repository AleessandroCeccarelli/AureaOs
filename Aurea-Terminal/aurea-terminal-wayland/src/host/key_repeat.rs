// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Key auto-repeat bookkeeping. Wayland sends no repeat events: the client
//! repeats a held key itself at the rate the compositor announced.

use std::time::Duration;

use calloop::{LoopHandle, RegistrationToken};

use super::keymap::KeyEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RepeatTiming {
    pub delay: Duration,
    pub interval: Duration,
}

/// `rate` is characters per second, `delay` milliseconds before the first
/// repeat. A rate of zero (or less) disables repeating.
pub fn repeat_timing(rate: i32, delay: i32) -> Option<RepeatTiming> {
    if rate <= 0 {
        return None;
    }
    Some(RepeatTiming {
        delay: Duration::from_millis(delay.max(0) as u64),
        interval: Duration::from_millis((1000 / rate as u64).max(1)),
    })
}

struct Active {
    key: u32,
    event: KeyEvent,
    token: Option<RegistrationToken>,
}

#[derive(Default)]
pub struct KeyRepeat {
    timing: Option<RepeatTiming>,
    active: Option<Active>,
}

impl KeyRepeat {
    pub fn set_timing(&mut self, timing: Option<RepeatTiming>) {
        self.timing = timing;
    }

    pub fn timing(&self) -> Option<RepeatTiming> {
        self.timing
    }

    pub fn begin(&mut self, key: u32, event: KeyEvent, token: Option<RegistrationToken>) {
        self.active = Some(Active { key, event, token });
    }

    /// The event to repeat and the interval to the next one.
    pub fn current(&self) -> Option<(KeyEvent, Duration)> {
        let timing = self.timing?;
        let active = self.active.as_ref()?;
        Some((active.event.clone(), timing.interval))
    }

    pub fn is_repeating(&self, key: u32) -> bool {
        self.active.as_ref().is_some_and(|active| active.key == key)
    }

    pub fn stop<State>(&mut self, handle: &LoopHandle<'static, State>) {
        if let Some(active) = self.active.take()
            && let Some(token) = active.token
        {
            handle.remove(token);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/host_key_repeat_tests.rs"]
mod tests;
