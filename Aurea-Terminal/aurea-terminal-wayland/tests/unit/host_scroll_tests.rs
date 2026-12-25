// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

use super::ScrollAccumulator;

#[test]
fn nothing_pushed_gives_nothing() {
    assert_eq!(ScrollAccumulator::default().take(), None);
}

#[test]
fn events_of_one_frame_are_summed() {
    let mut scroll = ScrollAccumulator::default();
    scroll.push_pixels(5.0);
    scroll.push_pixels(7.5);
    scroll.push_value120(120);
    assert_eq!(scroll.take(), Some((12.5, 120)));
    assert_eq!(scroll.take(), None);
}

#[test]
fn legacy_discrete_steps_become_value120() {
    let mut scroll = ScrollAccumulator::default();
    scroll.push_pixels(10.0);
    scroll.push_discrete(-2);
    assert_eq!(scroll.take(), Some((10.0, -240)));
}

#[test]
fn value120_takes_precedence_over_discrete() {
    let mut scroll = ScrollAccumulator::default();
    scroll.push_discrete(1);
    scroll.push_value120(60);
    assert_eq!(scroll.take(), Some((0.0, 60)));
}
