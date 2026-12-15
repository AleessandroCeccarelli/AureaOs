// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/desktop/dock/zones.rs.
use super::DockZoneGeometry;

    fn geometry(content_width: f32, scroll: f32) -> DockZoneGeometry {
        DockZoneGeometry::for_output(1920.0, 1000.0, 68.0, 300.0, 360.0, content_width, scroll)
            .unwrap()
    }

    #[test]
    fn center_content_never_changes_fixed_side_zone_geometry() {
        let short = geometry(800.0, 0.0);
        let long = geometry(2400.0, 0.0);
        assert_eq!(short.left(), long.left());
        assert_eq!(short.right(), long.right());
        assert_eq!(short.center_viewport(), long.center_viewport());
    }

    #[test]
    fn center_scroll_moves_only_center_content() {
        let initial = geometry(2400.0, 0.0);
        let scrolled = initial.scroll_center(240.0).unwrap();
        assert_eq!(initial.left(), scrolled.left());
        assert_eq!(initial.right(), scrolled.right());
        assert_eq!(initial.center_viewport(), scrolled.center_viewport());
        assert_eq!(scrolled.center_scroll_offset(), 240.0);
        assert_eq!(scrolled.center_content().x, 60.0);
    }

    #[test]
    fn center_scroll_is_clamped_to_content_extent() {
        let initial = geometry(2400.0, 0.0);
        let end = initial.scroll_center(f32::MAX).unwrap();
        assert_eq!(end.center_scroll_offset(), end.center_max_scroll());
        let start = end.scroll_center(-f32::MAX).unwrap();
        assert_eq!(start.center_scroll_offset(), 0.0);
    }

    #[test]
    fn center_hit_testing_is_clipped_to_its_own_viewport() {
        let dock = geometry(2400.0, 0.0);
        assert!(dock.center_contains((310.0, 1020.0)));
        assert!(!dock.center_contains((299.0, 1020.0)));
        assert!(!dock.center_contains((1560.0, 1020.0)));
    }

    #[test]
    fn invalid_or_overlapping_reservations_are_rejected() {
        assert!(DockZoneGeometry::for_output(800.0, 0.0, 60.0, 400.0, 400.0, 0.0, 0.0).is_none());
        assert!(
            DockZoneGeometry::for_output(800.0, 0.0, 60.0, 300.0, 200.0, 900.0, f32::NAN).is_none()
        );
    }
