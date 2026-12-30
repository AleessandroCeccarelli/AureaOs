// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Centring, cascading and dialogs.

use aurea_compositor::service::window_bridge::placement::{
    CASCADE_STEP, cascade_position, centered, dialog_position,
};
use aurea_windowing::WindowGeometry;

fn area() -> WindowGeometry {
    WindowGeometry::new(100, 50, 1000, 800)
}

#[test]
fn a_window_is_centred_in_the_work_area() {
    assert_eq!(centered(area(), (400, 300)), (400, 300));
}

#[test]
fn a_window_larger_than_the_area_is_anchored_at_its_origin() {
    assert_eq!(centered(area(), (2000, 2000)), (100, 50));
}

#[test]
fn the_first_window_of_an_application_is_centred() {
    assert_eq!(cascade_position(area(), (400, 300), None), (400, 300));
}

#[test]
fn the_next_window_is_offset_down_and_to_the_right() {
    assert_eq!(
        cascade_position(area(), (400, 300), Some((400, 300))),
        (400 + CASCADE_STEP, 300 + CASCADE_STEP)
    );
}

#[test]
fn the_cascade_starts_again_at_the_top_left_when_it_reaches_the_edge() {
    // 100+1000 = 1100 is the right edge; 700+400 would pass it after the step.
    assert_eq!(
        cascade_position(area(), (400, 300), Some((690, 100))),
        (100, 50)
    );
    // And the bottom edge.
    assert_eq!(
        cascade_position(area(), (400, 300), Some((200, 560))),
        (100, 50)
    );
}

#[test]
fn a_dialog_is_centred_on_its_parent() {
    let parent = WindowGeometry::new(300, 200, 600, 400);
    assert_eq!(dialog_position(parent, area(), (200, 100)), (500, 350));
}

#[test]
fn a_dialog_stays_inside_the_work_area() {
    // A parent at the right edge: the dialog would stick out.
    let parent = WindowGeometry::new(900, 600, 200, 200);
    let (x, y) = dialog_position(parent, area(), (400, 300));
    assert_eq!((x, y), (700, 550));
}
