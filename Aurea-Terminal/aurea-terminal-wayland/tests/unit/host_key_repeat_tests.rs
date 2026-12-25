// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

use std::time::Duration;

use super::{KeyRepeat, RepeatTiming, repeat_timing};
use crate::host::keymap::KeyEvent;
use xkeysym::Keysym;

#[test]
fn rate_zero_disables_repeat() {
    assert_eq!(repeat_timing(0, 600), None);
    assert_eq!(repeat_timing(-1, 600), None);
}

#[test]
fn rate_and_delay_become_durations() {
    assert_eq!(
        repeat_timing(25, 600),
        Some(RepeatTiming {
            delay: Duration::from_millis(600),
            interval: Duration::from_millis(40),
        })
    );
}

#[test]
fn absurd_rates_keep_a_positive_interval() {
    let timing = repeat_timing(100_000, 0).expect("timing");
    assert_eq!(timing.interval, Duration::from_millis(1));
}

#[test]
fn current_needs_both_timing_and_an_active_key() {
    let mut repeat = KeyRepeat::default();
    let event = KeyEvent {
        keysym: Keysym::a,
        utf8: Some("a".into()),
    };
    repeat.begin(30, event.clone(), None);
    assert!(repeat.current().is_none());
    repeat.set_timing(repeat_timing(25, 600));
    assert_eq!(repeat.current(), Some((event, Duration::from_millis(40))));
    assert!(repeat.is_repeating(30));
    assert!(!repeat.is_repeating(31));
}
