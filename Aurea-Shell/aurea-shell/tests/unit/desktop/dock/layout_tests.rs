// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/desktop/dock/layout.rs.
use super::DockLayout;
    use crate::desktop::{DesktopTheme, dock::DockAppearance};

    #[test]
    fn launcher_mark_is_left_anchored_and_protrudes_equally_above_and_below_the_shelf() {
        let appearance = DockAppearance::for_theme(DesktopTheme::Light);
        let layout = DockLayout::for_output((1920.0, 1080.0), appearance).unwrap();
        let surface = layout.surface();
        let mark = layout.launcher_mark();

        assert_eq!(surface.x, 0.0);
        assert_eq!(surface.width, 1920.0);
        assert_eq!(surface.y + surface.height, 1068.0);
        assert_eq!(surface.height, 68.0);
        assert!(mark.y < surface.y);
        assert!(mark.y + mark.height > surface.y + surface.height);
        assert_eq!(surface.y - mark.y, 10.0);
        assert_eq!(mark.y + mark.height - (surface.y + surface.height), 10.0);
        assert!(mark.y >= 0.0);
        assert!(mark.y + mark.height <= 1080.0);
        assert_eq!(mark.x, 18.0);
        assert!(mark.x + mark.width < layout.system_status().x);
        let status = layout.system_status();
        assert_eq!(status.y, surface.y);
        assert_eq!(status.height, surface.height);
        assert!(status.x >= 20.0);
        assert!(status.x + status.width <= surface.width - 20.0);
        assert!(status.x + status.width < mark.x || status.x > mark.x + mark.width);
    }

    #[test]
    fn launcher_mark_is_part_of_dock_pointer_hit_testing() {
        let appearance = DockAppearance::default();
        let layout = DockLayout::for_output((1280.0, 720.0), appearance).unwrap();
        let mark = layout.launcher_mark();
        assert!(layout.contains_pointer((mark.x + 2.0, mark.y + 2.0)));
        assert!(layout.surface().contains((mark.x + 2.0, mark.y + 2.0)));
    }

    #[test]
    fn invalid_or_too_small_outputs_are_rejected() {
        let appearance = DockAppearance::default();
        assert!(DockLayout::for_output((0.0, 720.0), appearance).is_none());
        assert!(DockLayout::for_output((1280.0, 40.0), appearance).is_none());
        assert!(DockLayout::for_output((f32::NAN, 720.0), appearance).is_none());
    }
