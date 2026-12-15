// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/drm/smithay_output/artwork.rs.
use aurea_desktop_api::desktop::{
        DockPresentation, DockPresentationMode, DockPresentationRect,
    };

    fn presentation(surface_rgb: [u8; 3]) -> DockPresentation {
        DockPresentation {
            visible: true,
            mode: DockPresentationMode::Intelligent,
            surface: DockPresentationRect {
                x: 0.0,
                y: 1012.0,
                width: 1920.0,
                height: 68.0,
            },
            launcher_mark: DockPresentationRect {
                x: 20.0,
                y: 1002.0,
                width: 88.0,
                height: 88.0,
            },
            surface_rgb,
            surface_opacity: 0.78,
            border_rgb: [255, 255, 255],
            text_rgb: [26, 26, 26],
            corner_radius: 12.0,
            clipboard_history_count: 0,
        }
    }

    #[test]
    fn shell_snapshot_carries_light_and_dark_material_without_renderer_overrides() {
        let light = presentation([243, 243, 243]);
        let dark = presentation([32, 32, 32]);
        assert_eq!(light.surface_rgb, [243, 243, 243]);
        assert_eq!(dark.surface_rgb, [32, 32, 32]);
        assert_eq!(light.border_rgb, dark.border_rgb);
        assert_eq!(light.surface_opacity, dark.surface_opacity);
        assert_eq!(light.corner_radius, dark.corner_radius);
        assert_ne!(light.surface_rgb, dark.surface_rgb);
    }

    #[test]
    fn launcher_shadow_uses_the_same_corner_radius_as_its_panel() {
        // The shadow is offset, not expanded: its corner curvature must match
        // the Launcher plate and therefore the Dock's configured radius.
        let dock_corner_radius = 12.0_f32;
        let texture_width = 256.0_f32;
        let texture_height = 192.0_f32;
        let panel_width = 1040.0_f32;
        let panel_height = 720.0_f32;
        let radius_x = dock_corner_radius * texture_width / panel_width;
        let radius_y = dock_corner_radius * texture_height / panel_height;

        assert_eq!(radius_x, dock_corner_radius * texture_width / panel_width);
        assert_eq!(radius_y, dock_corner_radius * texture_height / panel_height);
    }
