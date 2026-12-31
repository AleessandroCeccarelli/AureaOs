// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window
// Copyright (C) 2026 Alessandro Ceccarelli

use std::time::Duration;

use aurea_app_window::{
    ClickCount, ClickTracker, PointerButton, ScrollAccumulator, ScrollDelta, repeat_timing,
};

#[test]
fn clicks_in_the_same_place_and_time_count_up_and_start_again_after_three() {
    let mut clicks = ClickTracker::default();
    assert_eq!(clicks.press(1000, 10.0, 10.0), ClickCount::Single);
    assert_eq!(clicks.press(1200, 11.0, 10.0), ClickCount::Double);
    assert_eq!(clicks.press(1400, 10.0, 12.0), ClickCount::Triple);
    assert_eq!(clicks.press(1600, 10.0, 10.0), ClickCount::Single);
}

#[test]
fn a_slow_or_distant_click_starts_a_new_sequence() {
    let mut clicks = ClickTracker::default();
    clicks.press(1000, 10.0, 10.0);
    assert_eq!(clicks.press(1500, 10.0, 10.0), ClickCount::Single);
    assert_eq!(clicks.press(1600, 40.0, 10.0), ClickCount::Single);
    clicks.press(1700, 40.0, 10.0);
    clicks.reset();
    assert_eq!(clicks.press(1750, 40.0, 10.0), ClickCount::Single);
}

#[test]
fn a_wrapped_timestamp_still_counts() {
    let mut clicks = ClickTracker::default();
    clicks.press(u32::MAX - 100, 0.0, 0.0);
    assert_eq!(clicks.press(100, 0.0, 0.0), ClickCount::Double);
}

#[test]
fn evdev_codes_name_the_buttons() {
    assert_eq!(PointerButton::from_evdev(0x110), PointerButton::Left);
    assert_eq!(PointerButton::from_evdev(0x111), PointerButton::Right);
    assert_eq!(PointerButton::from_evdev(0x112), PointerButton::Middle);
    assert_eq!(
        PointerButton::from_evdev(0x113),
        PointerButton::Other(0x113)
    );
}

#[test]
fn key_repeat_follows_the_announced_rate_or_is_off() {
    let timing = repeat_timing(25, 600).unwrap();
    assert_eq!(timing.delay, Duration::from_millis(600));
    assert_eq!(timing.interval, Duration::from_millis(40));
    assert!(repeat_timing(0, 600).is_none());
    assert_eq!(
        repeat_timing(5000, -5).unwrap().interval,
        Duration::from_millis(1)
    );
}

#[test]
fn one_pointer_frame_is_one_scroll() {
    let mut scroll = ScrollAccumulator::default();
    assert_eq!(scroll.take(), None);
    scroll.push_pixels(10.0);
    scroll.push_pixels(5.0);
    scroll.push_value120(120);
    assert_eq!(
        scroll.take(),
        Some(ScrollDelta {
            pixels: 15.0,
            value120: 120
        })
    );
    assert_eq!(scroll.take(), None, "taking empties it");
}

#[test]
fn old_compositors_discrete_steps_become_120ths() {
    let mut scroll = ScrollAccumulator::default();
    scroll.push_discrete(-2);
    assert_eq!(
        scroll.take(),
        Some(ScrollDelta {
            pixels: 0.0,
            value120: -240
        })
    );
}
