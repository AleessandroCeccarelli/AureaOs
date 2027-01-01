// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_app_window::WindowState;
use aurea_conspectus_app::bar::{BAR_HEIGHT, BarHit, hit};

const OWN_FRAME: WindowState = WindowState {
    maximized: false,
    fullscreen: false,
    tiled: false,
    server_side_frame: false,
};
const SERVER_FRAME: WindowState = WindowState {
    server_side_frame: true,
    ..OWN_FRAME
};

#[test]
fn the_caption_buttons_sit_at_the_right_end() {
    let width = 800.0;
    assert_eq!(
        hit(width - 10.0, 10.0, width, OWN_FRAME),
        Some(BarHit::Close)
    );
    assert_eq!(
        hit(width - 60.0, 10.0, width, OWN_FRAME),
        Some(BarHit::Maximize)
    );
    assert_eq!(
        hit(width - 110.0, 10.0, width, OWN_FRAME),
        Some(BarHit::Minimize)
    );
    assert_eq!(
        hit(width - 200.0, 10.0, width, OWN_FRAME),
        Some(BarHit::Drag)
    );
}

#[test]
fn with_a_server_frame_the_whole_bar_drags() {
    assert_eq!(hit(790.0, 10.0, 800.0, SERVER_FRAME), Some(BarHit::Drag));
}

#[test]
fn below_the_bar_is_not_the_bar() {
    assert_eq!(hit(100.0, BAR_HEIGHT, 800.0, OWN_FRAME), None);
    assert_eq!(hit(-1.0, 5.0, 800.0, OWN_FRAME), None);
}
