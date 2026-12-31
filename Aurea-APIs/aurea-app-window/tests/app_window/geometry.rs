// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_app_window::{ResizeEdge, WindowState, edge_at};

const SIZE: (f64, f64) = (800.0, 600.0);

#[test]
fn edges_and_corners_are_found_by_position() {
    assert_eq!(edge_at((400.0, 2.0), SIZE, 8.0), Some(ResizeEdge::Top));
    assert_eq!(edge_at((400.0, 598.0), SIZE, 8.0), Some(ResizeEdge::Bottom));
    assert_eq!(edge_at((2.0, 300.0), SIZE, 8.0), Some(ResizeEdge::Left));
    assert_eq!(edge_at((798.0, 300.0), SIZE, 8.0), Some(ResizeEdge::Right));
    assert_eq!(edge_at((2.0, 2.0), SIZE, 8.0), Some(ResizeEdge::TopLeft));
    assert_eq!(edge_at((798.0, 2.0), SIZE, 8.0), Some(ResizeEdge::TopRight));
    assert_eq!(
        edge_at((2.0, 598.0), SIZE, 8.0),
        Some(ResizeEdge::BottomLeft)
    );
    assert_eq!(
        edge_at((798.0, 598.0), SIZE, 8.0),
        Some(ResizeEdge::BottomRight)
    );
}

#[test]
fn a_corner_reaches_four_times_the_border_along_each_side() {
    assert_eq!(edge_at((30.0, 2.0), SIZE, 8.0), Some(ResizeEdge::TopLeft));
    assert_eq!(edge_at((40.0, 2.0), SIZE, 8.0), Some(ResizeEdge::Top));
    assert_eq!(edge_at((2.0, 30.0), SIZE, 8.0), Some(ResizeEdge::TopLeft));
}

#[test]
fn the_middle_and_the_outside_belong_to_no_edge() {
    assert_eq!(edge_at((400.0, 300.0), SIZE, 8.0), None);
    assert_eq!(edge_at((-1.0, 300.0), SIZE, 8.0), None);
    assert_eq!(edge_at((800.0, 300.0), SIZE, 8.0), None);
}

#[test]
fn xdg_states_are_read_and_decide_who_draws_the_frame() {
    let bytes: Vec<u8> = [1_u32, 6]
        .iter()
        .flat_map(|state| state.to_ne_bytes())
        .collect();
    let state = WindowState::from_xdg_states(&bytes, false);
    assert!(state.maximized && state.tiled && !state.fullscreen);
    assert!(state.draws_own_frame());
    assert!(!state.has_rounded_corners());

    let plain = WindowState::from_xdg_states(&[], true);
    assert!(!plain.draws_own_frame());
    assert!(plain.has_rounded_corners());
}
