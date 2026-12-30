// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::{MAX_RENDER_SIDE, PageSize, RasterPage, Rotation, render_dimensions};

/// 2x1 page: left pixel red, right pixel blue.
fn two_pixels() -> RasterPage {
    RasterPage::new(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]).unwrap()
}

#[test]
fn a_buffer_of_the_wrong_size_is_refused() {
    assert!(RasterPage::new(2, 2, vec![0; 15]).is_none());
    assert!(RasterPage::new(0, 2, vec![]).is_none());
}

#[test]
fn rotating_turns_the_picture_clockwise() {
    let page = two_pixels();
    let quarter = page.rotated(Rotation::Quarter);
    assert_eq!((quarter.width(), quarter.height()), (1, 2));
    // Clockwise: the left (red) pixel ends up on top.
    assert_eq!(&quarter.rgba()[0..4], &[255, 0, 0, 255]);
    assert_eq!(&quarter.rgba()[4..8], &[0, 0, 255, 255]);

    let half = page.rotated(Rotation::Half);
    assert_eq!(&half.rgba()[0..4], &[0, 0, 255, 255]);

    let three = page.rotated(Rotation::ThreeQuarters);
    assert_eq!(&three.rgba()[0..4], &[0, 0, 255, 255]);
    assert_eq!(&three.rgba()[4..8], &[255, 0, 0, 255]);
}

#[test]
fn rotation_none_and_four_quarters_give_the_same_picture() {
    let page = two_pixels();
    assert_eq!(page.rotated(Rotation::None), page);
    let mut turned = page.clone();
    for _ in 0..4 {
        turned = turned.rotated(Rotation::Quarter);
    }
    assert_eq!(turned, page);
}

#[test]
fn render_size_follows_scale_and_respects_the_limits() {
    let size = PageSize {
        width: 100.0,
        height: 50.0,
    };
    assert_eq!(render_dimensions(size, 2.0), Some((200, 100)));
    assert_eq!(render_dimensions(size, 0.001), Some((1, 1)));
    assert_eq!(render_dimensions(size, 0.0), None);
    assert_eq!(render_dimensions(size, f32::NAN), None);
    assert_eq!(render_dimensions(size, MAX_RENDER_SIDE as f32), None);
    let big = PageSize {
        width: 10_000.0,
        height: 10_000.0,
    };
    assert_eq!(render_dimensions(big, 1.0), None);
}
