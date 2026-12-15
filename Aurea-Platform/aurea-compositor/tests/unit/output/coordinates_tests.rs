// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/output/coordinates.rs.
use super::*;

    #[test]
    fn translates_global_origin_before_scaling() {
        let space = OutputCoordinateSpace::new(
            LogicalPoint { x: 1920, y: 0 },
            ScaleFactor::from_percent(150).unwrap(),
        );

        assert_eq!(
            space.logical_to_physical(LogicalPoint { x: 2020, y: 80 }),
            Some(PhysicalPoint { x: 150, y: 120 })
        );
    }

    #[test]
    fn converts_back_to_global_logical_space() {
        let space = OutputCoordinateSpace::new(
            LogicalPoint { x: 1920, y: 100 },
            ScaleFactor::from_percent(125).unwrap(),
        );

        assert_eq!(
            space.physical_to_logical(PhysicalPoint { x: 125, y: 250 }),
            Some(LogicalPoint { x: 2020, y: 300 })
        );
    }

    #[test]
    fn mixed_scale_output_bounds_have_deterministic_edges() {
        let left = OutputLogicalBounds::from_physical_mode(
            LogicalPoint { x: 0, y: 0 },
            1920,
            1080,
            ScaleFactor::from_percent(100).unwrap(),
        )
        .unwrap();
        let right = OutputLogicalBounds::from_physical_mode(
            LogicalPoint { x: 1920, y: 0 },
            3840,
            2160,
            ScaleFactor::from_percent(200).unwrap(),
        )
        .unwrap();

        assert!(left.contains(LogicalPoint { x: 1919, y: 1079 }));
        assert!(!left.contains(LogicalPoint { x: 1920, y: 500 }));
        assert!(right.contains(LogicalPoint { x: 1920, y: 0 }));
        assert_eq!(
            right.size(),
            LogicalSize {
                width: 1920,
                height: 1080
            }
        );
    }

    #[test]
    fn surface_rect_intersects_output_when_area_overlaps() {
        let output = OutputLogicalBounds::from_physical_mode(
            LogicalPoint { x: 100, y: 50 },
            1920,
            1080,
            ScaleFactor::from_percent(100).unwrap(),
        )
        .unwrap();

        let surface = LogicalRect::new(
            LogicalPoint { x: 90, y: 60 },
            LogicalSize {
                width: 20,
                height: 20,
            },
        );

        assert!(output.intersects(surface));
    }

    #[test]
    fn surface_rect_touching_output_edge_does_not_intersect() {
        let output = OutputLogicalBounds::from_physical_mode(
            LogicalPoint { x: 100, y: 50 },
            1920,
            1080,
            ScaleFactor::from_percent(100).unwrap(),
        )
        .unwrap();

        let adjacent = LogicalRect::new(
            LogicalPoint { x: 2020, y: 50 },
            LogicalSize {
                width: 100,
                height: 100,
            },
        );

        assert!(!output.intersects(adjacent));
    }

    #[test]
    fn empty_or_overflowing_surface_rect_does_not_intersect() {
        let output = OutputLogicalBounds::from_physical_mode(
            LogicalPoint { x: 0, y: 0 },
            1920,
            1080,
            ScaleFactor::from_percent(100).unwrap(),
        )
        .unwrap();

        assert!(!output.intersects(LogicalRect::new(
            LogicalPoint { x: 10, y: 10 },
            LogicalSize {
                width: 0,
                height: 20
            },
        )));
        assert!(!output.intersects(LogicalRect::new(
            LogicalPoint { x: i64::MAX, y: 0 },
            LogicalSize {
                width: 10,
                height: 10
            },
        )));
    }

    #[test]
    fn rejects_zero_or_overflowing_output_bounds() {
        let scale = ScaleFactor::from_percent(100).unwrap();
        assert!(
            OutputLogicalBounds::from_physical_mode(LogicalPoint { x: 0, y: 0 }, 0, 1080, scale)
                .is_none()
        );
        assert!(
            OutputLogicalBounds::from_physical_mode(
                LogicalPoint { x: i64::MAX, y: 0 },
                1920,
                1080,
                scale
            )
            .is_none()
        );
    }

    #[test]
    fn rejects_coordinate_overflow() {
        let space = OutputCoordinateSpace::new(
            LogicalPoint { x: i64::MIN, y: 0 },
            ScaleFactor::from_percent(100).unwrap(),
        );

        assert_eq!(
            space.logical_to_physical(LogicalPoint { x: i64::MAX, y: 0 }),
            None
        );
    }
