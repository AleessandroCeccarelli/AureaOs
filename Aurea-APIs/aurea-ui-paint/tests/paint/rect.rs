// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_ui_paint::Rect;

#[test]
fn a_rectangle_knows_its_edges_and_what_it_contains() {
    let rect = Rect::new(10.0, 20.0, 30.0, 40.0);
    assert_eq!((rect.right(), rect.bottom()), (40.0, 60.0));
    assert!(rect.contains(10.0, 20.0));
    assert!(!rect.contains(40.0, 30.0), "the right edge is outside");
}

#[test]
fn rectangles_intersect_and_shrink() {
    let a = Rect::new(0.0, 0.0, 10.0, 10.0);
    let b = Rect::new(5.0, 5.0, 10.0, 10.0);
    assert_eq!(a.intersection(&b), Some(Rect::new(5.0, 5.0, 5.0, 5.0)));
    assert_eq!(
        a.intersection(&Rect::new(10.0, 0.0, 5.0, 5.0)),
        None,
        "touching is not overlapping"
    );
    assert_eq!(a.inset(2.0), Rect::new(2.0, 2.0, 6.0, 6.0));
    assert_eq!(a.inset(20.0).width, 0.0, "never negative");
}
