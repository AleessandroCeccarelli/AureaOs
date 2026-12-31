// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::{PageSize, Rotation};
use aurea_conspectus_viewer::PageLayout;

fn a4(count: usize) -> Vec<PageSize> {
    vec![
        PageSize {
            width: 100.0,
            height: 200.0
        };
        count
    ]
}

#[test]
fn pages_are_stacked_with_gaps_and_centred() {
    let layout = PageLayout::new(&a4(3), Rotation::None, 1.0, 300.0, 10.0, 20.0);
    let first = layout.rect(0).unwrap();
    let second = layout.rect(1).unwrap();
    assert_eq!(
        (first.x, first.y, first.width, first.height),
        (100.0, 20.0, 100.0, 200.0)
    );
    assert_eq!(second.y, 230.0);
    assert_eq!(
        layout.content_size(),
        (300.0, 20.0 + 3.0 * 200.0 + 2.0 * 10.0 + 20.0)
    );
    assert_eq!(layout.page_count(), 3);
    assert!(layout.rect(3).is_none());
}

#[test]
fn a_page_wider_than_the_window_widens_the_content() {
    let layout = PageLayout::new(&a4(1), Rotation::None, 5.0, 300.0, 10.0, 20.0);
    assert_eq!(layout.content_size().0, 540.0);
    assert_eq!(layout.rect(0).unwrap().x, 20.0);
}

#[test]
fn a_quarter_turn_swaps_the_sides() {
    let layout = PageLayout::new(&a4(1), Rotation::Quarter, 1.0, 100.0, 0.0, 0.0);
    let rect = layout.rect(0).unwrap();
    assert_eq!((rect.width, rect.height), (200.0, 100.0));
}

#[test]
fn the_page_under_a_row_is_found_and_gaps_go_to_the_nearest() {
    let layout = PageLayout::new(&a4(3), Rotation::None, 1.0, 100.0, 10.0, 0.0);
    // Pages cover 0..200, 210..410, 420..620.
    assert_eq!(layout.page_at(0.0), 0);
    assert_eq!(layout.page_at(199.0), 0);
    assert_eq!(layout.page_at(203.0), 0, "closer to the bottom of page 1");
    assert_eq!(layout.page_at(207.0), 1, "closer to the top of page 2");
    assert_eq!(layout.page_at(500.0), 2);
    assert_eq!(layout.page_at(9999.0), 2);
    assert_eq!(layout.page_at(-50.0), 0);
}

#[test]
fn the_visible_pages_are_those_touching_the_window() {
    let layout = PageLayout::new(&a4(5), Rotation::None, 1.0, 100.0, 10.0, 0.0);
    assert_eq!(layout.visible(0.0, 100.0), 0..1);
    assert_eq!(layout.visible(150.0, 260.0), 0..2);
    assert_eq!(layout.visible(210.0, 420.0), 1..2, "exactly page 2");
    assert_eq!(
        layout.visible(5000.0, 6000.0),
        5..5,
        "past the end: nothing"
    );
}

#[test]
fn an_empty_document_lays_out_to_nothing() {
    let layout = PageLayout::new(&[], Rotation::None, 1.0, 100.0, 10.0, 20.0);
    assert_eq!(layout.page_count(), 0);
    assert_eq!(layout.page_at(10.0), 0);
    assert_eq!(layout.visible(0.0, 100.0).len(), 0);
}
