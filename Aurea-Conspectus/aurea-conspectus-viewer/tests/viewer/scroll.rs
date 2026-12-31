// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::{PageSize, Rotation};
use aurea_conspectus_viewer::{PageLayout, Scroll};

const VIEWPORT: (f32, f32) = (300.0, 400.0);

fn layout(scale: f32) -> PageLayout {
    let sizes = vec![
        PageSize {
            width: 100.0,
            height: 200.0
        };
        10
    ];
    PageLayout::new(&sizes, Rotation::None, scale, VIEWPORT.0, 10.0, 0.0)
}

#[test]
fn scrolling_stays_inside_the_content() {
    let layout = layout(1.0);
    let content = layout.content_size();
    let scroll = Scroll::default().by(0.0, -50.0, content, VIEWPORT);
    assert_eq!(scroll.y, 0.0);
    let scroll = scroll.by(0.0, 1.0e9, content, VIEWPORT);
    assert_eq!(scroll.y, content.1 - VIEWPORT.1);
    assert_eq!(
        scroll.by(40.0, 0.0, content, VIEWPORT).x,
        0.0,
        "nothing to scroll sideways"
    );
}

#[test]
fn a_page_is_brought_to_the_top() {
    let layout = layout(1.0);
    let scroll = Scroll::default().to_page(&layout, 3, 0.0, VIEWPORT);
    assert_eq!(scroll.y, layout.rect(3).unwrap().y);
    let last = Scroll::default().to_page(&layout, 9, 0.0, VIEWPORT);
    assert_eq!(
        last.y,
        layout.content_size().1 - VIEWPORT.1,
        "the end stops the scroll"
    );
}

#[test]
fn zooming_keeps_the_point_under_the_pointer_in_place() {
    let before = layout(1.0);
    let after = layout(2.0);
    // Look at the middle of page 4 (row 40 of the window shows it).
    let scroll = Scroll {
        x: 0.0,
        y: before.rect(4).unwrap().y + 100.0 - 40.0,
    };
    let zoomed = scroll.after_zoom(&before, &after, 40.0, VIEWPORT);
    let page = after.rect(4).unwrap();
    assert!((zoomed.y + 40.0 - (page.y + page.height / 2.0)).abs() < 1.0);
}

#[test]
fn zooming_out_at_the_end_never_leaves_the_content() {
    let before = layout(2.0);
    let after = layout(1.0);
    let end = Scroll {
        x: 0.0,
        y: before.content_size().1,
    }
    .clamped(before.content_size(), VIEWPORT);
    let zoomed = end.after_zoom(&before, &after, 0.0, VIEWPORT);
    assert!(zoomed.y <= after.content_size().1 - VIEWPORT.1);
    assert!(zoomed.y >= 0.0);
}
