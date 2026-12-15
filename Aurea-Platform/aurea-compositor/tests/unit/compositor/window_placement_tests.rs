// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/compositor/window_placement.rs.
use super::centered_window_origin;

    #[test]
    fn centers_window_in_primary_output_logical_bounds() {
        assert_eq!(
            centered_window_origin((0.0, 0.0), (1920.0, 1080.0), (720.0, 440.0)),
            Some((600, 320))
        );
    }

    #[test]
    fn preserves_nonzero_monitor_origin() {
        assert_eq!(
            centered_window_origin((1920.0, 120.0), (1280.0, 720.0), (720.0, 440.0)),
            Some((2200, 260))
        );
    }

    #[test]
    fn keeps_oversized_window_origin_inside_output() {
        assert_eq!(
            centered_window_origin((0.0, 0.0), (640.0, 480.0), (800.0, 600.0)),
            Some((0, 0))
        );
    }

    #[test]
    fn rejects_non_finite_coordinates() {
        assert_eq!(
            centered_window_origin((f64::NAN, 0.0), (1920.0, 1080.0), (720.0, 440.0)),
            None
        );
    }
