// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Raster
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

#[test]
fn output_raster_scale_is_at_least_two_and_rounds_up_fractions() {
    assert_eq!(output_raster_scale(1.0), 2);
    assert_eq!(output_raster_scale(1.25), 2);
    assert_eq!(output_raster_scale(1.5), 2);
    assert_eq!(output_raster_scale(2.0), 2);
    assert_eq!(output_raster_scale(2.25), 3);
    assert_eq!(output_raster_scale(3.0), 3);
    assert_eq!(output_raster_scale(100.0), 4);
}

#[test]
fn output_raster_scale_tolerates_bad_input() {
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(output_raster_scale(bad), 2);
    }
}
