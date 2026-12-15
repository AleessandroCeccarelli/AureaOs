// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/compositor/popup_placement.rs.
use super::target_relative_to_parent;
    use crate::output::coordinates::{LogicalPoint, LogicalSize, OutputLogicalBounds};

    #[test]
    fn converts_global_output_bounds_to_parent_window_coordinates() {
        let bounds = OutputLogicalBounds::from_logical_size(
            LogicalPoint { x: 1920, y: -120 },
            LogicalSize {
                width: 1280,
                height: 720,
            },
        )
        .unwrap();

        let target = target_relative_to_parent(bounds, (2000, 80).into()).unwrap();
        assert_eq!(target.loc, (-80, -200).into());
        assert_eq!(target.size, (1280, 720).into());
    }

    #[test]
    fn rejects_relative_coordinates_that_overflow_protocol_geometry() {
        let bounds = OutputLogicalBounds::from_logical_size(
            LogicalPoint {
                x: i64::MAX - 100,
                y: 0,
            },
            LogicalSize {
                width: 50,
                height: 50,
            },
        )
        .unwrap();

        assert!(target_relative_to_parent(bounds, (i32::MIN, 0).into()).is_none());
    }
