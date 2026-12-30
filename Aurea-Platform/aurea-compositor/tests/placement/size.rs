// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! The size of a new window.

use aurea_compositor::service::window_bridge::placement::choose_size;

const WORK: (u32, u32) = (1920, 1000);

#[test]
fn without_a_request_a_window_takes_sixty_percent() {
    assert_eq!(choose_size(None, None, None, (1600, 900)), (960, 540));
}

#[test]
fn the_default_size_is_capped_on_a_large_display() {
    assert_eq!(choose_size(None, None, None, WORK), (1152, 600));
    assert_eq!(choose_size(None, None, None, (3840, 2160)), (1280, 800));
}

#[test]
fn the_requested_size_is_used() {
    assert_eq!(choose_size(Some((800, 600)), None, None, WORK), (800, 600));
}

#[test]
fn a_zero_side_of_a_request_falls_back_to_the_default() {
    assert_eq!(choose_size(Some((800, 0)), None, None, WORK), (800, 600));
}

#[test]
fn the_clients_limits_apply() {
    assert_eq!(
        choose_size(Some((100, 100)), Some((300, 200)), None, WORK),
        (300, 200)
    );
    assert_eq!(
        choose_size(Some((1500, 900)), None, Some((1000, 0)), WORK),
        (1000, 900)
    );
}

#[test]
fn a_window_is_never_larger_than_the_work_area() {
    assert_eq!(
        choose_size(Some((5000, 5000)), None, None, WORK),
        (1920, 1000)
    );
    assert_eq!(
        choose_size(None, Some((4000, 4000)), None, WORK),
        (1920, 1000)
    );
}

#[test]
fn a_window_is_at_least_one_pixel() {
    assert_eq!(choose_size(None, None, None, (1, 1)), (1, 1));
}
