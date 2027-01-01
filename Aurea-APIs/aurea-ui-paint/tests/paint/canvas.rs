// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_ui_paint::{Canvas, Color, Radii, Rect};

use crate::support::{blank, pixel};

const RED: Color = Color::rgb(255, 0, 0);

#[test]
fn a_canvas_needs_exactly_its_pixels() {
    let mut small = vec![0; 15];
    assert!(Canvas::new(&mut small, 2, 2, 1).is_none());
    let mut ok = blank(2, 2);
    assert!(Canvas::new(&mut ok, 0, 2, 1).is_none());
    let canvas = Canvas::new(&mut ok, 2, 2, 1).unwrap();
    assert_eq!(canvas.device_size(), (2, 2));
    assert_eq!(canvas.size(), (2.0, 2.0));
}

#[test]
fn a_filled_rectangle_is_solid_inside_and_untouched_outside() {
    let mut buffer = blank(20, 20);
    let mut canvas = Canvas::new(&mut buffer, 20, 20, 1).unwrap();
    canvas.fill_rect(Rect::new(5.0, 5.0, 10.0, 10.0), RED);
    assert_eq!(pixel(&buffer, 20, 10, 10), [0, 0, 255, 255], "B G R A");
    assert_eq!(pixel(&buffer, 20, 5, 5), [0, 0, 255, 255], "first pixel");
    assert_eq!(pixel(&buffer, 20, 14, 14), [0, 0, 255, 255], "last pixel");
    assert_eq!(pixel(&buffer, 20, 4, 10), [0; 4]);
    assert_eq!(pixel(&buffer, 20, 15, 10), [0; 4]);
}

#[test]
fn the_device_scale_multiplies_positions_and_sizes() {
    let mut buffer = blank(40, 40);
    let mut canvas = Canvas::new(&mut buffer, 40, 40, 2).unwrap();
    assert_eq!(canvas.size(), (20.0, 20.0));
    canvas.fill_rect(Rect::new(5.0, 5.0, 10.0, 10.0), RED);
    assert_eq!(pixel(&buffer, 40, 10, 10), [0, 0, 255, 255]);
    assert_eq!(pixel(&buffer, 40, 29, 29), [0, 0, 255, 255]);
    assert_eq!(pixel(&buffer, 40, 9, 20), [0; 4]);
    assert_eq!(pixel(&buffer, 40, 30, 20), [0; 4]);
}

#[test]
fn rounded_corners_are_cut_and_anti_aliased() {
    let mut buffer = blank(40, 40);
    let mut canvas = Canvas::new(&mut buffer, 40, 40, 1).unwrap();
    canvas.fill_rounded_rect(Rect::new(0.0, 0.0, 40.0, 40.0), Radii::all(10.0), RED);
    assert_eq!(
        pixel(&buffer, 40, 0, 0),
        [0; 4],
        "the very corner is outside"
    );
    assert_eq!(pixel(&buffer, 40, 20, 20), [0, 0, 255, 255]);
    assert_eq!(
        pixel(&buffer, 40, 20, 0),
        [0, 0, 255, 255],
        "the straight edge is solid"
    );
    let partial = (0..10)
        .flat_map(|y| (0..10).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let alpha = pixel(&buffer, 40, x, y)[3];
            alpha > 0 && alpha < 255
        })
        .count();
    assert!(partial >= 1, "pixels along the arc are partly covered");
}

#[test]
fn only_the_asked_corners_round() {
    let mut buffer = blank(40, 40);
    let mut canvas = Canvas::new(&mut buffer, 40, 40, 1).unwrap();
    canvas.fill_rounded_rect(Rect::new(0.0, 0.0, 40.0, 40.0), Radii::top(12.0), RED);
    assert_eq!(pixel(&buffer, 40, 0, 0), [0; 4]);
    assert_eq!(pixel(&buffer, 40, 39, 0), [0; 4]);
    assert_eq!(pixel(&buffer, 40, 0, 39), [0, 0, 255, 255]);
    assert_eq!(pixel(&buffer, 40, 39, 39), [0, 0, 255, 255]);
}

#[test]
fn a_radius_larger_than_the_shape_makes_a_pill() {
    let mut buffer = blank(40, 20);
    let mut canvas = Canvas::new(&mut buffer, 40, 20, 1).unwrap();
    canvas.fill_rounded_rect(Rect::new(0.0, 0.0, 40.0, 20.0), Radii::all(500.0), RED);
    assert_eq!(pixel(&buffer, 40, 0, 0), [0; 4]);
    assert_eq!(pixel(&buffer, 40, 20, 10), [0, 0, 255, 255]);
    assert!(
        pixel(&buffer, 40, 0, 10)[3] > 200,
        "the middle of the round end is almost solid"
    );
}

#[test]
fn a_stroke_draws_a_ring_and_leaves_the_inside() {
    let mut buffer = blank(30, 30);
    let mut canvas = Canvas::new(&mut buffer, 30, 30, 1).unwrap();
    canvas.stroke_rounded_rect(Rect::new(0.0, 0.0, 30.0, 30.0), Radii::default(), 2.0, RED);
    assert_eq!(pixel(&buffer, 30, 0, 15), [0, 0, 255, 255]);
    assert_eq!(pixel(&buffer, 30, 1, 15), [0, 0, 255, 255]);
    assert_eq!(pixel(&buffer, 30, 3, 15), [0; 4], "inside the line");
    assert_eq!(pixel(&buffer, 30, 15, 15), [0; 4]);
}

#[test]
fn translucent_colours_blend_over_what_is_there() {
    let mut buffer = blank(4, 4);
    let mut canvas = Canvas::new(&mut buffer, 4, 4, 1).unwrap();
    canvas.clear(Color::rgb(0, 0, 255));
    canvas.fill_rect(Rect::new(0.0, 0.0, 4.0, 4.0), Color::rgba(255, 0, 0, 128));
    let [blue, green, red, alpha] = pixel(&buffer, 4, 1, 1);
    assert_eq!(alpha, 255);
    assert_eq!(green, 0);
    assert!((125..=131).contains(&red), "about half red: {red}");
    assert!((124..=130).contains(&blue), "about half blue: {blue}");
}

#[test]
fn a_translucent_colour_on_nothing_is_premultiplied() {
    let mut buffer = blank(2, 2);
    let mut canvas = Canvas::new(&mut buffer, 2, 2, 1).unwrap();
    canvas.fill_rect(
        Rect::new(0.0, 0.0, 2.0, 2.0),
        Color::rgba(255, 255, 255, 128),
    );
    assert_eq!(pixel(&buffer, 2, 0, 0), [128, 128, 128, 128]);
}

#[test]
fn the_clip_keeps_drawing_inside_its_area() {
    let mut buffer = blank(20, 20);
    let mut canvas = Canvas::new(&mut buffer, 20, 20, 1).unwrap();
    canvas.set_clip(Some(Rect::new(5.0, 5.0, 5.0, 5.0)));
    canvas.fill_rect(Rect::new(0.0, 0.0, 20.0, 20.0), RED);
    canvas.set_clip(None);
    canvas.fill_rect(Rect::new(15.0, 15.0, 2.0, 2.0), RED);
    assert_eq!(pixel(&buffer, 20, 7, 7), [0, 0, 255, 255]);
    assert_eq!(pixel(&buffer, 20, 4, 7), [0; 4]);
    assert_eq!(pixel(&buffer, 20, 10, 7), [0; 4]);
    assert_eq!(
        pixel(&buffer, 20, 15, 15),
        [0, 0, 255, 255],
        "the clip was lifted"
    );
}

#[test]
fn drawing_outside_the_surface_is_harmless() {
    let mut buffer = blank(10, 10);
    let mut canvas = Canvas::new(&mut buffer, 10, 10, 1).unwrap();
    canvas.fill_rounded_rect(Rect::new(-50.0, -50.0, 200.0, 200.0), Radii::all(8.0), RED);
    canvas.fill_rect(Rect::new(500.0, 500.0, 5.0, 5.0), RED);
    canvas.fill_rect(Rect::new(1.0, 1.0, -5.0, 0.0), RED);
    assert_eq!(pixel(&buffer, 10, 5, 5), [0, 0, 255, 255]);
}

#[test]
fn a_line_covers_its_path_and_only_its_path() {
    let mut buffer = blank(30, 30);
    let mut canvas = Canvas::new(&mut buffer, 30, 30, 1).unwrap();
    canvas.stroke_line((5.0, 15.0), (25.0, 15.0), 2.0, RED);
    assert_eq!(pixel(&buffer, 30, 15, 14)[3], 255);
    assert_eq!(pixel(&buffer, 30, 15, 15)[3], 255);
    assert_eq!(pixel(&buffer, 30, 15, 10), [0; 4]);
    assert_eq!(pixel(&buffer, 30, 1, 15), [0; 4], "before the start");
}

#[test]
fn a_diagonal_line_is_anti_aliased() {
    let mut buffer = blank(30, 30);
    let mut canvas = Canvas::new(&mut buffer, 30, 30, 1).unwrap();
    canvas.stroke_line((5.0, 5.0), (25.0, 25.0), 1.0, RED);
    assert!(pixel(&buffer, 30, 15, 15)[3] > 200, "on the line");
    let edge = pixel(&buffer, 30, 15, 17)[3];
    assert!(edge < 255, "off the line it fades: {edge}");
    assert_eq!(pixel(&buffer, 30, 25, 5), [0; 4]);
}

#[test]
fn a_line_scales_with_the_canvas_and_a_point_is_a_dot() {
    let mut buffer = blank(60, 60);
    let mut canvas = Canvas::new(&mut buffer, 60, 60, 2).unwrap();
    canvas.stroke_line((5.0, 15.0), (25.0, 15.0), 2.0, RED);
    canvas.stroke_line((10.0, 5.0), (10.0, 5.0), 2.0, RED);
    assert_eq!(pixel(&buffer, 60, 30, 30)[3], 255);
    assert_eq!(pixel(&buffer, 60, 30, 26)[3], 0);
    assert_eq!(pixel(&buffer, 60, 20, 10)[3], 255, "the dot");
}
