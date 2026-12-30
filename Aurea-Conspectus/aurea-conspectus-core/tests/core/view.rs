// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::{
    MAX_ZOOM, MIN_ZOOM, PageSize, Rotation, ViewState, Viewport, ZoomMode,
};

const PAGE: PageSize = PageSize {
    width: 800.0,
    height: 1000.0,
};
const WINDOW: Viewport = Viewport {
    width: 400.0,
    height: 400.0,
};

#[test]
fn a_view_starts_on_the_first_page_fitting_the_page() {
    let view = ViewState::new(3);
    assert_eq!(view.current_page(), 0);
    assert_eq!(view.zoom(), ZoomMode::FitPage);
    assert_eq!(view.rotation(), Rotation::None);
}

#[test]
fn a_document_always_has_at_least_one_page() {
    assert_eq!(ViewState::new(0).page_count(), 1);
}

#[test]
fn navigation_stops_at_both_ends() {
    let mut view = ViewState::new(2);
    assert!(!view.previous_page());
    assert!(view.next_page());
    assert!(!view.next_page());
    assert_eq!(view.current_page(), 1);
    assert!(!view.go_to(2));
    assert!(view.go_to(0));
}

#[test]
fn fit_page_and_fit_width_use_the_window() {
    let mut view = ViewState::new(1);
    assert!((view.scale(PAGE, WINDOW) - 0.4).abs() < 1e-6);
    view.set_zoom(ZoomMode::FitWidth);
    assert!((view.scale(PAGE, WINDOW) - 0.5).abs() < 1e-6);
    view.set_zoom(ZoomMode::ActualSize);
    assert_eq!(view.scale(PAGE, WINDOW), 1.0);
}

#[test]
fn rotating_a_quarter_turn_swaps_width_and_height_for_fitting() {
    let mut view = ViewState::new(1);
    view.set_zoom(ZoomMode::FitWidth);
    view.rotate_clockwise();
    assert!((view.scale(PAGE, WINDOW) - 0.4).abs() < 1e-6);
    view.rotate_clockwise();
    assert!((view.scale(PAGE, WINDOW) - 0.5).abs() < 1e-6);
}

#[test]
fn four_turns_come_back_and_counter_clockwise_undoes_clockwise() {
    let mut view = ViewState::new(1);
    for _ in 0..4 {
        view.rotate_clockwise();
    }
    assert_eq!(view.rotation(), Rotation::None);
    view.rotate_counter_clockwise();
    assert_eq!(view.rotation().degrees(), 270);
}

#[test]
fn zoom_in_and_out_move_one_step_from_what_is_on_screen() {
    let mut view = ViewState::new(1);
    // Fit page shows 40 %; the next step up is 50 %, then 67 %.
    view.zoom_in(PAGE, WINDOW);
    assert_eq!(view.zoom(), ZoomMode::Factor(0.5));
    view.zoom_in(PAGE, WINDOW);
    assert_eq!(view.zoom(), ZoomMode::Factor(0.67));
    view.zoom_out(PAGE, WINDOW);
    assert_eq!(view.zoom(), ZoomMode::Factor(0.5));
}

#[test]
fn zoom_never_leaves_its_limits() {
    let mut view = ViewState::new(1);
    view.set_zoom(ZoomMode::Factor(100.0));
    assert_eq!(view.zoom(), ZoomMode::Factor(MAX_ZOOM));
    view.zoom_in(PAGE, WINDOW);
    assert_eq!(view.zoom(), ZoomMode::Factor(MAX_ZOOM));
    view.set_zoom(ZoomMode::Factor(0.0));
    assert_eq!(view.zoom(), ZoomMode::Factor(MIN_ZOOM));
    view.zoom_out(PAGE, WINDOW);
    assert_eq!(view.zoom(), ZoomMode::Factor(MIN_ZOOM));
}

#[test]
fn a_degenerate_page_or_window_does_not_break_the_scale() {
    let view = ViewState::new(1);
    assert_eq!(
        view.scale(
            PageSize {
                width: 0.0,
                height: 10.0
            },
            WINDOW
        ),
        1.0
    );
    let tiny = Viewport {
        width: 0.0,
        height: 0.0,
    };
    assert_eq!(view.scale(PAGE, tiny), MIN_ZOOM);
}
