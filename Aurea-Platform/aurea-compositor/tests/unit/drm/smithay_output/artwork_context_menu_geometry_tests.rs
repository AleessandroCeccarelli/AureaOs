// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/drm/smithay_output/artwork.rs.
use super::context_menu_geometry;
    use crate::{
        output::{DisplayOutput, OutputMode},
        renderer::RenderTarget,
    };
    use aurea_desktop_api::desktop::{DesktopContextMenuLayout, DesktopPoint, DesktopRect};

    fn target(origin: (i32, i32), scale: u32) -> RenderTarget {
        let mode = OutputMode::new(1920, 1080, 60_000).unwrap();
        let output = DisplayOutput::new(1, "DP-1", vec![mode], mode, scale).unwrap();
        RenderTarget::from_output(&output, origin).unwrap()
    }

    fn menu(anchor: DesktopPoint, output: DesktopRect) -> DesktopContextMenuLayout {
        DesktopContextMenuLayout::at(anchor, output).unwrap()
    }

    #[test]
    fn context_menu_uses_output_local_coordinates_at_native_scale() {
        let output = DesktopRect::new(DesktopPoint::new(0, 0), 1920, 1080).unwrap();
        let menu = menu(DesktopPoint::new(300, 200), output);

        assert_eq!(
            context_menu_geometry(&menu, &target((0, 0), 1)),
            Some(((300.0, 200.0), (248, 160)))
        );
    }

    #[test]
    fn context_menu_scales_its_bounds_for_hidpi_outputs() {
        let output = DesktopRect::new(DesktopPoint::new(0, 0), 1920, 1080).unwrap();
        let menu = menu(DesktopPoint::new(300, 200), output);

        assert_eq!(
            context_menu_geometry(&menu, &target((0, 0), 2)),
            Some(((600.0, 400.0), (496, 320)))
        );
    }

    #[test]
    fn context_menu_coordinates_are_relative_to_the_monitor_under_pointer() {
        let output = DesktopRect::new(DesktopPoint::new(1920, 0), 1920, 1080).unwrap();
        let menu = menu(DesktopPoint::new(2100, 200), output);

        assert_eq!(
            context_menu_geometry(&menu, &target((1920, 0), 1)),
            Some(((180.0, 200.0), (248, 160)))
        );
    }
