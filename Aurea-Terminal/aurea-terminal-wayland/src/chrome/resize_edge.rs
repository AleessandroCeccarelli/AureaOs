// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Which window edge or corner a point close to the border belongs to.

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

/// The edge or corner at (`x`, `y`) of a `size` window, all logical pixels.
/// `border` is the grab thickness; corners extend four times that along each
/// side, so a corner is easy to hit with a touchpad.
pub fn edge_at((x, y): (f64, f64), (width, height): (f64, f64), border: f64) -> Option<ResizeEdge> {
    if x < 0.0 || y < 0.0 || x >= width || y >= height {
        return None;
    }
    let reach = border * 4.0;
    let left = x < border;
    let right = x >= width - border;
    let top = y < border;
    let bottom = y >= height - border;
    let near_left = x < reach;
    let near_right = x >= width - reach;
    let near_top = y < reach;
    let near_bottom = y >= height - reach;
    match (
        (left, right, top, bottom),
        (near_left, near_right, near_top, near_bottom),
    ) {
        ((_, _, true, _), (true, _, _, _)) | ((true, _, _, _), (_, _, true, _)) => {
            Some(ResizeEdge::TopLeft)
        }
        ((_, _, true, _), (_, true, _, _)) | ((_, true, _, _), (_, _, true, _)) => {
            Some(ResizeEdge::TopRight)
        }
        ((_, _, _, true), (true, _, _, _)) | ((true, _, _, _), (_, _, _, true)) => {
            Some(ResizeEdge::BottomLeft)
        }
        ((_, _, _, true), (_, true, _, _)) | ((_, true, _, _), (_, _, _, true)) => {
            Some(ResizeEdge::BottomRight)
        }
        ((_, _, true, _), _) => Some(ResizeEdge::Top),
        ((_, _, _, true), _) => Some(ResizeEdge::Bottom),
        ((true, _, _, _), _) => Some(ResizeEdge::Left),
        ((_, true, _, _), _) => Some(ResizeEdge::Right),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/chrome_resize_edge_tests.rs"]
mod tests;
