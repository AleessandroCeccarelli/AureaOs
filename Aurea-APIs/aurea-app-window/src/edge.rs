// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window
// Copyright (C) 2026 Alessandro Ceccarelli

/// Which window edge or corner a point close to the border belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeEdge {
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// The edge or corner at (`x`, `y`) of a window of `size`, in logical pixels.
/// `border` is the grab thickness; corners reach four times that along each
/// side, so a corner is easy to hit with a touchpad. `None` away from the
/// border and outside the window.
pub fn edge_at((x, y): (f64, f64), (width, height): (f64, f64), border: f64) -> Option<ResizeEdge> {
    if x < 0.0 || y < 0.0 || x >= width || y >= height {
        return None;
    }
    let reach = border * 4.0;
    let on_left = x < border;
    let on_right = x >= width - border;
    let on_top = y < border;
    let on_bottom = y >= height - border;
    let near_left = x < reach;
    let near_right = x >= width - reach;
    let near_top = y < reach;
    let near_bottom = y >= height - reach;

    if (on_top && near_left) || (on_left && near_top) {
        Some(ResizeEdge::TopLeft)
    } else if (on_top && near_right) || (on_right && near_top) {
        Some(ResizeEdge::TopRight)
    } else if (on_bottom && near_left) || (on_left && near_bottom) {
        Some(ResizeEdge::BottomLeft)
    } else if (on_bottom && near_right) || (on_right && near_bottom) {
        Some(ResizeEdge::BottomRight)
    } else if on_top {
        Some(ResizeEdge::Top)
    } else if on_bottom {
        Some(ResizeEdge::Bottom)
    } else if on_left {
        Some(ResizeEdge::Left)
    } else if on_right {
        Some(ResizeEdge::Right)
    } else {
        None
    }
}
