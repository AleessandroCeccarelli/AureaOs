// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_app::PageView;
use aurea_conspectus_core::{PageSize, RasterPage, Rotation, ZoomMode};
use aurea_conspectus_viewer::Colors;

use crate::support::{pixel, red_of};

const COLORS: Colors = Colors {
    background: [50, 50, 50, 255],
    paper: [250, 250, 250, 255],
};

fn view(count: usize) -> PageView {
    let mut view = PageView::new(vec![
        PageSize {
            width: 600.0,
            height: 800.0
        };
        count
    ]);
    view.resize(800, 600, 1);
    view
}

#[test]
fn a_new_view_fits_the_width_and_starts_at_the_first_page() {
    let view = view(5);
    assert_eq!(view.zoom(), ZoomMode::FitWidth);
    assert_eq!(view.current_page(), 0);
    assert_eq!(view.page_count(), 5);
    // 800 wide, 16 margin each side: 768 for a 600 wide page.
    assert!((view.render_scale() - 768.0 / 600.0).abs() < 0.001);
}

#[test]
fn the_device_scale_multiplies_the_render_scale() {
    let mut view = PageView::new(vec![PageSize {
        width: 600.0,
        height: 800.0,
    }]);
    view.resize(1600, 1200, 2);
    assert!((view.render_scale() - 2.0 * 768.0 / 600.0).abs() < 0.001);
}

#[test]
fn scrolling_changes_the_page_being_read() {
    let mut view = view(5);
    assert_eq!(view.current_page(), 0);
    view.scroll_screens(1.0);
    view.scroll_screens(1.0);
    view.scroll_screens(1.0);
    assert!(view.current_page() >= 1);
    view.scroll_to_bottom();
    assert_eq!(view.current_page(), 4);
    view.scroll_to_top();
    assert_eq!(view.current_page(), 0);
    assert_eq!(view.scroll_offset().1, 0.0);
}

#[test]
fn a_page_can_be_brought_to_the_top_and_the_ends_are_checked() {
    let mut view = view(5);
    assert!(view.go_to_page(2));
    assert_eq!(view.current_page(), 2);
    let top = view.page_rect(2).unwrap().y;
    assert!(view.scroll_offset().1 <= top && top - view.scroll_offset().1 < 40.0);
    assert!(!view.go_to_page(5));
    assert_eq!(view.current_page(), 2);
    assert!(view.next_page());
    assert_eq!(view.current_page(), 3);
    assert!(view.go_to_page(4));
    assert!(!view.next_page());
}

#[test]
fn previous_first_returns_to_the_top_of_the_page_then_goes_back() {
    let mut view = view(5);
    view.go_to_page(2);
    view.scroll_by(0.0, 200.0);
    assert!(view.previous_page());
    assert_eq!(view.current_page(), 2, "back to the top of the same page");
    assert!(view.previous_page());
    assert_eq!(view.current_page(), 1);
    view.go_to_page(0);
    assert!(!view.previous_page());
}

#[test]
fn zooming_changes_the_scale_and_fixed_zoom_modes_are_exact() {
    let mut view = view(3);
    let fit = view.render_scale();
    view.zoom_in(300.0);
    assert!(view.render_scale() > fit);
    assert!(matches!(view.zoom(), ZoomMode::Factor(_)));
    view.zoom_out(300.0);
    view.zoom_out(300.0);
    assert!(view.render_scale() < fit);
    view.set_zoom(ZoomMode::ActualSize, 300.0);
    assert!((view.render_scale() - 1.0).abs() < 0.001);
    view.set_zoom(ZoomMode::FitPage, 300.0);
    assert!(
        (view.render_scale() - 568.0 / 800.0).abs() < 0.001,
        "the height limits a whole page"
    );
}

#[test]
fn the_scale_does_not_change_while_scrolling_between_pages_of_other_sizes() {
    let sizes = vec![
        PageSize {
            width: 600.0,
            height: 800.0,
        },
        PageSize {
            width: 300.0,
            height: 400.0,
        },
        PageSize {
            width: 900.0,
            height: 500.0,
        },
    ];
    let mut view = PageView::new(sizes);
    view.resize(800, 600, 1);
    let scale = view.render_scale();
    view.go_to_page(1);
    assert_eq!(view.render_scale(), scale);
    view.scroll_to_bottom();
    assert_eq!(view.render_scale(), scale);
}

#[test]
fn a_turn_swaps_the_sides_and_can_be_undone() {
    let mut view = view(3);
    let before = view.page_rect(0).unwrap();
    view.rotate(true);
    assert_eq!(view.rotation(), Rotation::Quarter);
    let after = view.page_rect(0).unwrap();
    assert!(
        after.width < before.width + 1.0,
        "fit width: a turned page is as wide as the window allows"
    );
    view.rotate(false);
    assert_eq!(view.rotation(), Rotation::None);
    assert_eq!(view.page_rect(0), Some(before));
}

#[test]
fn pictures_are_asked_for_once_nearest_first_and_again_after_a_zoom() {
    let mut view = view(20);
    let (generation, first) = view.wanted();
    assert!(!first.is_empty());
    assert_eq!(first[0].page, 0, "the page in view comes first");
    assert!(
        first.iter().all(|key| key.page <= 2),
        "only what is in view and one ahead: {first:?}"
    );
    let (same, none) = view.wanted();
    assert_eq!(same, generation);
    assert!(none.is_empty(), "nothing is asked for twice");

    view.zoom_in(300.0);
    let (next, again) = view.wanted();
    assert!(next > generation, "a zoom starts a new generation");
    assert!(!again.is_empty());
}

#[test]
fn scrolling_asks_for_the_new_pages() {
    let mut view = view(20);
    view.wanted();
    view.go_to_page(10);
    let (_, keys) = view.wanted();
    assert!(keys.iter().any(|key| key.page == 10));
    assert!(
        keys.iter().all(|key| (8..=12).contains(&key.page)),
        "only pages near page 10: {keys:?}"
    );
}

#[test]
fn a_page_shows_as_paper_until_its_picture_arrives() {
    let mut view = view(3);
    let (_, keys) = view.wanted();
    let frame = view.compose(COLORS);
    let (x, y) = (400, 100);
    assert_eq!(pixel(&frame, 800, x, y), COLORS.paper);

    for key in keys {
        let raster = RasterPage::new(2, 2, [red_of(key.page), 0, 0, 255].repeat(4)).unwrap();
        view.accept(key, Some(raster));
    }
    let frame = view.compose(COLORS);
    assert_eq!(pixel(&frame, 800, x, y), [0, 0, red_of(0), 255], "B G R A");
    assert_eq!(
        pixel(&frame, 800, 2, y),
        COLORS.background,
        "the margin beside the page"
    );
}

#[test]
fn a_picture_that_could_not_be_drawn_is_not_asked_for_again_at_this_zoom() {
    let mut view = view(2);
    let (_, keys) = view.wanted();
    for key in &keys {
        view.accept(*key, None);
    }
    let (_, again) = view.wanted();
    assert!(again.is_empty());
}

#[test]
fn changes_are_reported_once() {
    let mut view = view(3);
    assert!(view.take_dirty());
    assert!(!view.take_dirty());
    view.scroll_by(0.0, 10.0);
    assert!(view.is_dirty());
    assert!(view.take_dirty());
    view.scroll_by(0.0, 0.0);
    assert!(
        !view.is_dirty(),
        "a scroll that moves nothing changes nothing"
    );
}

#[test]
fn a_resize_keeps_the_place_in_the_document() {
    let mut view = view(10);
    view.go_to_page(4);
    view.resize(1000, 700, 1);
    assert_eq!(view.current_page(), 4);
}
