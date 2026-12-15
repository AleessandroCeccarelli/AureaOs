// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/compositor/surface_output_reconciliation.rs.
use super::*;

    #[test]
    fn logical_dimensions_apply_buffer_scale() {
        assert_eq!(
            logical_dimensions(1920, 1080, 2, smithay::utils::Transform::Normal),
            (Some(960), Some(540))
        );
    }

    #[test]
    fn rotated_buffers_swap_logical_dimensions() {
        assert_eq!(
            logical_dimensions(1920, 1080, 1, smithay::utils::Transform::_90),
            (Some(1080), Some(1920))
        );
    }

    #[test]
    fn invalid_buffer_scale_is_rejected() {
        assert_eq!(
            logical_dimensions(1920, 1080, 0, smithay::utils::Transform::Normal),
            (None, None)
        );
    }

    #[test]
    fn empty_surface_rect_is_rejected() {
        assert!(
            valid_rect(
                LogicalPoint { x: 10, y: 20 },
                LogicalSize {
                    width: 0,
                    height: 100,
                },
            )
            .is_none()
        );
    }

    #[test]
    fn overflowing_surface_rect_is_rejected() {
        assert!(
            valid_rect(
                LogicalPoint { x: i64::MAX, y: 0 },
                LogicalSize {
                    width: 1,
                    height: 100,
                },
            )
            .is_none()
        );
    }

    #[test]
    fn valid_surface_rect_preserves_global_geometry() {
        let origin = LogicalPoint { x: -1920, y: 120 };
        let size = LogicalSize {
            width: 800,
            height: 600,
        };

        let rect = valid_rect(origin, size).unwrap();
        assert_eq!(rect.origin(), origin);
        assert_eq!(rect.size(), size);
    }
