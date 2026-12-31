// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::{PageSize, RasterPage, Rotation};
use aurea_conspectus_viewer::{Colors, PageLayout, Scroll, compose};

const COLORS: Colors = Colors {
    background: [50, 50, 50, 255],
    paper: [250, 250, 250, 255],
};

fn layout() -> PageLayout {
    let sizes = vec![
        PageSize {
            width: 20.0,
            height: 20.0
        };
        2
    ];
    PageLayout::new(&sizes, Rotation::None, 1.0, 40.0, 10.0, 0.0)
}

fn pixel(frame: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * width + x) * 4) as usize;
    frame[at..at + 4].try_into().unwrap()
}

/// A red page, in RGBA as the renderer delivers it.
fn red(side: u32) -> RasterPage {
    let pixels = [255, 0, 0, 255].repeat((side * side) as usize);
    RasterPage::new(side, side, pixels).unwrap()
}

#[test]
fn pages_are_drawn_where_the_layout_puts_them_and_colours_are_bgra() {
    let page = red(20);
    let frame = compose(40, 60, Scroll::default(), &layout(), COLORS, |index| {
        (index == 0).then_some(&page)
    });
    assert_eq!(frame.len(), 40 * 60 * 4);
    assert_eq!(
        pixel(&frame, 40, 20, 10),
        [0, 0, 255, 255],
        "red page, as B G R A"
    );
    assert_eq!(
        pixel(&frame, 40, 5, 10),
        COLORS.background,
        "beside the page"
    );
    assert_eq!(pixel(&frame, 40, 20, 25), COLORS.background, "in the gap");
    assert_eq!(
        pixel(&frame, 40, 20, 40),
        COLORS.paper,
        "page 2 has no picture yet"
    );
}

#[test]
fn scrolling_moves_the_pages_and_clips_them() {
    let page = red(20);
    let frame = compose(
        40,
        20,
        Scroll { x: 0.0, y: 15.0 },
        &layout(),
        COLORS,
        |_| Some(&page),
    );
    assert_eq!(
        pixel(&frame, 40, 20, 0),
        [0, 0, 255, 255],
        "bottom of page 1 still shows"
    );
    assert_eq!(pixel(&frame, 40, 20, 6), COLORS.background, "then the gap");
    assert_eq!(pixel(&frame, 40, 20, 15), [0, 0, 255, 255], "then page 2");
}

#[test]
fn a_picture_of_another_size_is_stretched_to_the_place() {
    let small = red(5);
    let frame = compose(40, 30, Scroll::default(), &layout(), COLORS, |_| {
        Some(&small)
    });
    assert_eq!(pixel(&frame, 40, 10, 0), [0, 0, 255, 255]);
    assert_eq!(pixel(&frame, 40, 29, 19), [0, 0, 255, 255]);
}

#[test]
fn nothing_scrolled_into_view_gives_a_plain_background() {
    let frame = compose(
        10,
        10,
        Scroll { x: 0.0, y: 5000.0 },
        &layout(),
        COLORS,
        |_| None,
    );
    assert!(frame.chunks(4).all(|pixel| pixel == COLORS.background));
}
