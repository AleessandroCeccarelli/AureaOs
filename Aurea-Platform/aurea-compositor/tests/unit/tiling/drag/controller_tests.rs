// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/tiling/drag/controller.rs.
use super::*;

    fn window() -> TileRect {
        TileRect::new(200, 150, 800, 600).unwrap()
    }

    fn output() -> TileRect {
        TileRect::new(0, 0, 1920, 1080).unwrap()
    }

    #[test]
    fn controller_does_not_move_before_threshold() {
        let mut drag = MoveDragController::begin((240.0, 175.0), window(), 6.0).unwrap();
        assert_eq!(
            drag.update((243.0, 177.0), Some(output()), 8),
            Some(DragUpdate::Pending)
        );
        assert!(!drag.is_active());
    }

    #[test]
    fn controller_preserves_grab_offset_after_activation() {
        let mut drag = MoveDragController::begin((240.0, 175.0), window(), 6.0).unwrap();
        assert_eq!(
            drag.update((340.0, 275.0), Some(output()), 8),
            Some(DragUpdate::Active {
                window: TileRect::new(300, 250, 800, 600).unwrap(),
                snap: None,
            })
        );
    }

    #[test]
    fn controller_returns_edge_preview_only_after_activation() {
        let mut drag = MoveDragController::begin((240.0, 175.0), window(), 6.0).unwrap();
        assert_eq!(
            drag.update((3.0, 500.0), Some(output()), 8),
            Some(DragUpdate::Active {
                window: TileRect::new(-37, 475, 800, 600).unwrap(),
                snap: preview_at((3.0, 500.0), output(), 8),
            })
        );
    }

    #[test]
    fn controller_finish_reports_activation_once() {
        let mut pending = MoveDragController::begin((0.0, 0.0), window(), 5.0).unwrap();
        assert!(!pending.finish());
        assert!(!pending.finish());

        let mut active = MoveDragController::begin((0.0, 0.0), window(), 5.0).unwrap();
        assert!(active.update((5.0, 0.0), None, 0).is_some());
        assert!(active.finish());
        assert!(!active.finish());
    }

    #[test]
    fn controller_rejects_non_finite_samples_without_changing_geometry() {
        let mut drag = MoveDragController::begin((240.0, 175.0), window(), 6.0).unwrap();
        assert_eq!(
            drag.update((f64::NAN, 175.0), Some(output()), 8),
            Some(DragUpdate::Pending)
        );
        assert_eq!(
            drag.update((248.0, 175.0), Some(output()), 8),
            Some(DragUpdate::Active {
                window: TileRect::new(208, 150, 800, 600).unwrap(),
                snap: None,
            })
        );
    }
