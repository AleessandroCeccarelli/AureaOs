// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-core/src/metrics.rs.
use super::*;

    #[test]
    fn derives_grid_from_physical_pixels_and_cell_advance() {
        let geometry = TerminalGeometry::from_pixels(
            PixelSize::new(3840, 2160).unwrap(),
            CellMetrics::new(16, 32).unwrap(),
        )
        .unwrap();
        let size = geometry.terminal_size();
        assert_eq!((size.columns(), size.rows()), (240, 67));
        assert_eq!((size.pixel_width(), size.pixel_height()), (3840, 2160));
        assert_eq!(geometry.unused_bottom_pixels(), 16);
    }

    #[test]
    fn preserves_fractional_cell_remainders_without_overstating_grid() {
        let geometry = TerminalGeometry::from_pixels(
            PixelSize::new(1001, 701).unwrap(),
            CellMetrics::new(9, 17).unwrap(),
        )
        .unwrap();
        let size = geometry.terminal_size();
        assert_eq!((size.columns(), size.rows()), (111, 41));
        assert_eq!(geometry.unused_right_pixels(), 2);
        assert_eq!(geometry.unused_bottom_pixels(), 4);
    }

    #[test]
    fn zero_dimensions_are_rejected_by_validated_value_types() {
        assert!(PixelSize::new(0, 600).is_none());
        assert!(PixelSize::new(800, 0).is_none());
        assert!(CellMetrics::new(0, 16).is_none());
        assert!(CellMetrics::new(8, 0).is_none());
    }

    #[test]
    fn rejects_dimensions_that_do_not_fit_pty_winsize() {
        assert_eq!(
            TerminalGeometry::from_pixels(
                PixelSize::new(70_000, 700).unwrap(),
                CellMetrics::new(8, 16).unwrap(),
            )
            .unwrap_err(),
            GeometryError::PixelDimensionTooLarge,
        );
    }

    #[test]
    fn rejects_surfaces_smaller_than_one_cell() {
        assert_eq!(
            TerminalGeometry::from_pixels(
                PixelSize::new(7, 15).unwrap(),
                CellMetrics::new(8, 16).unwrap(),
            )
            .unwrap_err(),
            GeometryError::GridTooSmall,
        );
    }
