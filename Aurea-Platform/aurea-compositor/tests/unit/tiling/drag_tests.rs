// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/tiling/drag.rs.
use super::*;

    fn output() -> TileRect {
        TileRect::new(100, 50, 1920, 1080).unwrap()
    }

    #[test]
    fn detects_each_output_edge_in_global_coordinates() {
        let area = output();
        assert_eq!(
            preview_at((101.0, 500.0), area, 8).unwrap().target,
            SnapTarget::Left
        );
        assert_eq!(
            preview_at((2018.0, 500.0), area, 8).unwrap().target,
            SnapTarget::Right
        );
        assert_eq!(
            preview_at((900.0, 51.0), area, 8).unwrap().target,
            SnapTarget::Top
        );
        assert_eq!(
            preview_at((900.0, 1129.0), area, 8).unwrap().target,
            SnapTarget::Bottom
        );
    }

    #[test]
    fn output_corners_snap_to_quadrants_before_single_edges() {
        let area = output();
        let cases = [
            ((101.0, 51.0), SnapTarget::TopLeft, (108, 58)),
            ((2019.0, 51.0), SnapTarget::TopRight, (1064, 58)),
            ((101.0, 1129.0), SnapTarget::BottomLeft, (108, 594)),
            ((2019.0, 1129.0), SnapTarget::BottomRight, (1064, 594)),
        ];

        for (pointer, target, origin) in cases {
            let preview = preview_at(pointer, area, 8).unwrap();
            assert_eq!(preview.target, target);
            assert_eq!((preview.rect.x, preview.rect.y), origin);
        }
    }

    #[test]
    fn ignores_pointer_positions_outside_the_output_or_away_from_edges() {
        let area = output();
        assert!(preview_at((900.0, 500.0), area, 8).is_none());
        assert!(preview_at((99.0, 500.0), area, 8).is_none());
        assert!(preview_at((2020.0, 500.0), area, 8).is_none());
    }

    #[test]
    fn preview_rect_stays_inside_output_and_respects_outer_gap() {
        let area = output();
        let preview = preview_at((101.0, 500.0), area, 8).unwrap();
        assert_eq!(preview.rect.x, area.x + 8);
        assert_eq!(preview.rect.y, area.y + 8);
        assert!(preview.rect.width > 0);
        assert!(preview.rect.height > 0);
        assert!(preview.rect.x + preview.rect.width < area.x + area.width);
    }

    #[test]
    fn rejects_invalid_geometry_and_non_finite_pointer_positions() {
        assert!(preview_at((f64::NAN, 20.0), output(), 8).is_none());
        assert!(
            preview_at(
                (10.0, 10.0),
                TileRect {
                    width: 0,
                    ..output()
                },
                8
            )
            .is_none()
        );
    }

    #[test]
    fn drag_session_preserves_grab_offset_without_window_jump() {
        let window = TileRect::new(200, 150, 800, 600).unwrap();
        let mut drag = DragSession::begin((240.0, 175.0), window).unwrap();
        assert_eq!(drag.window_rect(), Some(window));
        assert!(drag.update((340.0, 275.0)));
        assert_eq!(
            drag.window_rect(),
            Some(TileRect::new(300, 250, 800, 600).unwrap())
        );
    }

    #[test]
    fn drag_session_can_preview_arbitrary_pointer_samples_without_mutating_state() {
        let window = TileRect::new(200, 150, 800, 600).unwrap();
        let drag = DragSession::begin((240.0, 175.0), window).unwrap();

        assert_eq!(
            drag.window_rect_at((340.0, 275.0)),
            Some(TileRect::new(300, 250, 800, 600).unwrap())
        );
        assert_eq!(drag.window_rect(), Some(window));
        assert!(drag.window_rect_at((f64::NAN, 275.0)).is_none());
    }

    #[test]
    fn drag_session_requires_threshold_and_rejects_invalid_motion() {
        let window = TileRect::new(200, 150, 800, 600).unwrap();
        let mut drag = DragSession::begin((240.0, 175.0), window).unwrap();
        assert!(!drag.crossed_threshold(4.0));
        assert!(!drag.update((f64::INFINITY, 175.0)));
        assert!(!drag.crossed_threshold(4.0));
        assert!(drag.update((245.0, 175.0)));
        assert!(drag.crossed_threshold(4.0));
    }

    #[test]
    fn drag_session_exposes_snap_preview_at_current_pointer() {
        let window = TileRect::new(200, 150, 800, 600).unwrap();
        let mut drag = DragSession::begin((240.0, 175.0), window).unwrap();
        assert!(drag.update((101.0, 500.0)));
        assert_eq!(
            drag.snap_preview(output(), 8).unwrap().target,
            SnapTarget::Left
        );
    }

    #[test]
    fn dropping_over_window_builds_adjacent_split_preview() {
        let target = TileRect::new(100, 100, 1000, 700).unwrap();
        let preview = split_preview_over_window((120.0, 400.0), target, 8, 320, 240).unwrap();
        assert_eq!(preview.axis, super::super::SplitAxis::Horizontal);
        assert_eq!(preview.dragged_rect.x, target.x);
        assert!(preview.target_rect.x > preview.dragged_rect.x);
        assert_eq!(
            preview.target_rect.x,
            preview.dragged_rect.x + preview.dragged_rect.width + 8
        );
    }

    #[test]
    fn horizontal_window_split_preserves_target_bounds_and_gap() {
        let target = TileRect::new(120, 80, 1200, 800).unwrap();
        let gap = 12;
        let preview = split_preview_over_window((130.0, 480.0), target, gap, 320, 240).unwrap();

        let left = if preview.dragged_rect.x < preview.target_rect.x {
            preview.dragged_rect
        } else {
            preview.target_rect
        };
        let right = if preview.dragged_rect.x < preview.target_rect.x {
            preview.target_rect
        } else {
            preview.dragged_rect
        };

        assert_eq!(left.x, target.x);
        assert_eq!(right.x + right.width, target.x + target.width);
        assert_eq!(right.x - (left.x + left.width), gap);
        assert_eq!(left.y, target.y);
        assert_eq!(right.y, target.y);
        assert_eq!(left.height, target.height);
        assert_eq!(right.height, target.height);
    }

    #[test]
    fn vertical_window_split_preserves_target_bounds_and_gap() {
        let target = TileRect::new(120, 80, 1200, 800).unwrap();
        let gap = 10;
        let preview = split_preview_over_window((720.0, 90.0), target, gap, 320, 240).unwrap();

        let top = if preview.dragged_rect.y < preview.target_rect.y {
            preview.dragged_rect
        } else {
            preview.target_rect
        };
        let bottom = if preview.dragged_rect.y < preview.target_rect.y {
            preview.target_rect
        } else {
            preview.dragged_rect
        };

        assert_eq!(top.y, target.y);
        assert_eq!(bottom.y + bottom.height, target.y + target.height);
        assert_eq!(bottom.y - (top.y + top.height), gap);
        assert_eq!(top.x, target.x);
        assert_eq!(bottom.x, target.x);
        assert_eq!(top.width, target.width);
        assert_eq!(bottom.width, target.width);
    }

    #[test]
    fn dropping_over_window_rejects_too_small_split_geometry() {
        let target = TileRect::new(100, 100, 500, 300).unwrap();
        assert!(split_preview_over_window((110.0, 250.0), target, 8, 320, 240).is_none());
    }

    #[test]
    fn dropping_over_window_selects_vertical_split_near_top_or_bottom() {
        let target = TileRect::new(100, 100, 1000, 700).unwrap();
        let preview = split_preview_over_window((600.0, 110.0), target, 8, 320, 240).unwrap();
        assert_eq!(preview.axis, super::super::SplitAxis::Vertical);
        assert_eq!(preview.dragged_rect.y, target.y);
        assert!(preview.target_rect.y > preview.dragged_rect.y);
    }
