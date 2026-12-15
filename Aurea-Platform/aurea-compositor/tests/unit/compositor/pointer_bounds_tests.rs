// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/compositor/pointer_bounds.rs.
use super::*;

    fn output(x: f64, y: f64, width: f64, height: f64) -> OutputGeometry {
        OutputGeometry::new(x, y, width, height).unwrap()
    }

    #[test]
    fn keeps_locations_inside_an_output_unchanged() {
        let point = Point::from((24.5, 18.25));
        assert_eq!(
            constrain_to_outputs(point, [output(0.0, 0.0, 100.0, 80.0)]),
            Some(point)
        );
    }

    #[test]
    fn clamps_locations_beyond_output_edges() {
        assert_eq!(
            constrain_to_outputs(Point::from((150.0, 90.0)), [output(0.0, 0.0, 100.0, 80.0)]),
            Some(Point::from((99.0, 79.0)))
        );
    }

    #[test]
    fn moves_locations_in_monitor_gaps_to_the_nearest_output() {
        let left = output(0.0, 0.0, 100.0, 100.0);
        let right = output(120.0, 0.0, 100.0, 100.0);

        assert_eq!(
            constrain_to_outputs(Point::from((110.0, 50.0)), [left, right]),
            Some(Point::from((120.0, 50.0)))
        );
    }

    #[test]
    fn pointer_crosses_adjacent_outputs_with_different_dpi_scales() {
        let standard = output(0.0, 0.0, 1920.0, 1080.0);
        let fractional = output(1920.0, 0.0, 2048.0, 1152.0);

        let left_edge = Point::from((1919.5, 540.0));
        let right_edge = Point::from((1920.5, 540.0));

        assert_eq!(
            constrain_to_outputs(left_edge, [standard, fractional]),
            Some(left_edge)
        );
        assert_eq!(
            constrain_to_outputs(right_edge, [standard, fractional]),
            Some(right_edge)
        );
    }

    #[test]
    fn mixed_scale_output_gap_clamps_to_nearest_logical_edge() {
        let standard = output(0.0, 0.0, 1920.0, 1080.0);
        let fractional = output(2000.0, 0.0, 2048.0, 1152.0);

        assert_eq!(
            constrain_to_outputs(Point::from((1960.0, 540.0)), [standard, fractional]),
            Some(Point::from((2000.0, 540.0)))
        );
    }

    #[test]
    fn supports_outputs_with_negative_global_origins() {
        let point = Point::from((-150.0, 20.0));
        assert_eq!(
            constrain_to_outputs(point, [output(-200.0, 0.0, 100.0, 80.0)]),
            Some(point)
        );
    }

    #[test]
    fn returns_none_when_no_output_is_enabled() {
        assert_eq!(constrain_to_outputs(Point::from((0.0, 0.0)), []), None);
    }

    #[test]
    fn rejects_non_finite_requested_pointer_locations() {
        assert_eq!(
            constrain_to_outputs(
                Point::from((f64::NAN, 10.0)),
                [output(0.0, 0.0, 100.0, 80.0)]
            ),
            None
        );
        assert_eq!(
            constrain_to_outputs(
                Point::from((10.0, f64::INFINITY)),
                [output(0.0, 0.0, 100.0, 80.0)]
            ),
            None
        );
    }

    #[test]
    fn rejects_invalid_output_geometry() {
        assert!(OutputGeometry::new(0.0, 0.0, 0.0, 100.0).is_none());
        assert!(OutputGeometry::new(0.0, 0.0, f64::NAN, 100.0).is_none());
        assert!(OutputGeometry::new(f64::MAX, 0.0, f64::MAX, 100.0).is_none());
        assert!(OutputGeometry::new(0.0, f64::MAX, 100.0, f64::MAX).is_none());
    }
