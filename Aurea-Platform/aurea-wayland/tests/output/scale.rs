// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::support::output;
use aurea_wayland::WaylandOutputTransform;
use aurea_wayland::{integer_scale, logical_rect};

#[test]
fn integer_scale_rounds_up() {
    assert_eq!(integer_scale(120), 1);
    assert_eq!(integer_scale(121), 2);
    assert_eq!(integer_scale(150), 2);
    assert_eq!(integer_scale(180), 2);
    assert_eq!(integer_scale(240), 2);
    assert_eq!(integer_scale(480), 4);
}

#[test]
fn integer_scale_is_never_below_one() {
    assert_eq!(integer_scale(0), 1);
}

#[test]
fn logical_size_divides_by_scale() {
    let mut o = output(1, "eDP-1");
    o.scale_120 = 180;
    let rect = logical_rect(&o);
    assert_eq!((rect.width, rect.height), (1280, 720));
}

#[test]
fn logical_size_rounds_to_nearest() {
    let mut o = output(1, "eDP-1");
    o.mode.width_px = 1366;
    o.mode.height_px = 768;
    o.scale_120 = 150;
    let rect = logical_rect(&o);
    assert_eq!((rect.width, rect.height), (1093, 614));
}

#[test]
fn rotation_swaps_the_logical_axes() {
    let mut o = output(1, "DP-1");
    o.transform = WaylandOutputTransform::Rotate90;
    let rect = logical_rect(&o);
    assert_eq!((rect.width, rect.height), (1080, 1920));
}

#[test]
fn logical_rect_keeps_the_position() {
    let mut o = output(1, "DP-1");
    o.position = (-1920, 40);
    let rect = logical_rect(&o);
    assert_eq!((rect.x, rect.y), (-1920, 40));
}
