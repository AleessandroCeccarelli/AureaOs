// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/input/pointing/touchscreen_transform.rs.
use super::transform_touch_coordinates_native;
use crate::output::OutputTransform;

const WIDTH: f64 = 100.0;
const HEIGHT: f64 = 60.0;

#[test]
fn normal_orientation_preserves_coordinates() {
    assert_eq!(
        transform_touch_coordinates_native(OutputTransform::Normal, 20.0, 15.0, WIDTH, HEIGHT),
        Some((20.0, 15.0))
    );
}

#[test]
fn all_eight_orientations_map_the_top_left_corner() {
    let cases = [
        (OutputTransform::Normal, (0.0, 0.0)),
        (OutputTransform::Rotate90, (59.0, 0.0)),
        (OutputTransform::Rotate180, (99.0, 59.0)),
        (OutputTransform::Rotate270, (0.0, 99.0)),
        (OutputTransform::Flipped, (99.0, 0.0)),
        (OutputTransform::Flipped90, (0.0, 0.0)),
        (OutputTransform::Flipped180, (0.0, 59.0)),
        (OutputTransform::Flipped270, (59.0, 99.0)),
    ];
    for (transform, expected) in cases {
        assert_eq!(
            transform_touch_coordinates_native(transform, 0.0, 0.0, WIDTH, HEIGHT),
            Some(expected),
            "{transform:?}"
        );
    }
}

#[test]
fn all_eight_orientations_map_all_four_pixel_corners_without_edge_drift() {
    let cases = [
        (
            OutputTransform::Normal,
            [(0.0, 0.0), (99.0, 0.0), (0.0, 59.0), (99.0, 59.0)],
        ),
        (
            OutputTransform::Rotate90,
            [(59.0, 0.0), (59.0, 99.0), (0.0, 0.0), (0.0, 99.0)],
        ),
        (
            OutputTransform::Rotate180,
            [(99.0, 59.0), (0.0, 59.0), (99.0, 0.0), (0.0, 0.0)],
        ),
        (
            OutputTransform::Rotate270,
            [(0.0, 99.0), (0.0, 0.0), (59.0, 99.0), (59.0, 0.0)],
        ),
        (
            OutputTransform::Flipped,
            [(99.0, 0.0), (0.0, 0.0), (99.0, 59.0), (0.0, 59.0)],
        ),
        (
            OutputTransform::Flipped90,
            [(0.0, 0.0), (0.0, 99.0), (59.0, 0.0), (59.0, 99.0)],
        ),
        (
            OutputTransform::Flipped180,
            [(0.0, 59.0), (99.0, 59.0), (0.0, 0.0), (99.0, 0.0)],
        ),
        (
            OutputTransform::Flipped270,
            [(59.0, 99.0), (59.0, 0.0), (0.0, 99.0), (0.0, 0.0)],
        ),
    ];
    let corners = [(0.0, 0.0), (99.0, 0.0), (0.0, 59.0), (99.0, 59.0)];

    for (transform, expected) in cases {
        for (corner, expected_point) in corners.into_iter().zip(expected) {
            assert_eq!(
                transform_touch_coordinates_native(transform, corner.0, corner.1, WIDTH, HEIGHT),
                Some(expected_point),
                "{transform:?} at {corner:?}"
            );
        }
    }
}

#[test]
fn single_pixel_extents_remain_well_defined() {
    for transform in [
        OutputTransform::Normal,
        OutputTransform::Rotate90,
        OutputTransform::Rotate180,
        OutputTransform::Rotate270,
        OutputTransform::Flipped,
        OutputTransform::Flipped90,
        OutputTransform::Flipped180,
        OutputTransform::Flipped270,
    ] {
        assert_eq!(
            transform_touch_coordinates_native(transform, 0.0, 0.0, 1.0, 1.0),
            Some((0.0, 0.0)),
            "{transform:?}"
        );
    }
}

#[test]
fn quarter_turns_swap_output_extents() {
    assert_eq!(
        transform_touch_coordinates_native(OutputTransform::Rotate90, 100.0, 60.0, WIDTH, HEIGHT),
        Some((0.0, 99.0))
    );
    assert_eq!(
        transform_touch_coordinates_native(OutputTransform::Rotate270, 100.0, 60.0, WIDTH, HEIGHT),
        Some((59.0, 0.0))
    );
}

#[test]
fn rejects_non_finite_and_empty_geometry() {
    assert_eq!(
        transform_touch_coordinates_native(OutputTransform::Normal, f64::NAN, 0.0, WIDTH, HEIGHT),
        None
    );
    assert_eq!(
        transform_touch_coordinates_native(OutputTransform::Normal, 0.0, 0.0, 0.0, HEIGHT),
        None
    );
}

#[test]
fn clamps_out_of_range_device_coordinates() {
    assert_eq!(
        transform_touch_coordinates_native(OutputTransform::Normal, 150.0, -10.0, WIDTH, HEIGHT),
        Some((99.0, 0.0))
    );
}

#[test]
fn aurea_transform_domain_matches_all_eight_touch_orientations() {
    let cases = [
        (OutputTransform::Normal, (59.0, 29.0)),
        (OutputTransform::Rotate90, (30.0, 59.0)),
        (OutputTransform::Rotate180, (40.0, 30.0)),
        (OutputTransform::Rotate270, (29.0, 40.0)),
        (OutputTransform::Flipped, (40.0, 29.0)),
        (OutputTransform::Flipped90, (29.0, 59.0)),
        (OutputTransform::Flipped180, (59.0, 30.0)),
        (OutputTransform::Flipped270, (30.0, 40.0)),
    ];

    for (transform, expected) in cases {
        assert_eq!(
            transform_touch_coordinates_native(transform, 59.0, 29.0, WIDTH, HEIGHT),
            Some(expected),
            "{transform:?}"
        );
    }
}
