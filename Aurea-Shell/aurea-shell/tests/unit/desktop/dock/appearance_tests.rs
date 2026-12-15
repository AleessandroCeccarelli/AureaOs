// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/desktop/dock/appearance.rs.
use super::DockAppearance;
    use crate::desktop::DesktopTheme;

    #[test]
    fn launcher_mark_is_prominent_and_protrudes_above_and_below_the_dock() {
        let appearance = DockAppearance::default();
        assert!(appearance.launcher_mark_height > appearance.surface_height);
        assert!(appearance.launcher_mark_height > appearance.quick_launch_icon_size);
        assert!(appearance.running_application_icon_size > appearance.quick_launch_icon_size);
    }

    #[test]
    fn material_values_are_in_renderable_ranges() {
        let appearance = DockAppearance::default();
        assert!((0.0..=1.0).contains(&appearance.surface_opacity));
        assert!(appearance.corner_radius > 0.0);
    }

    #[test]
    fn dock_surface_adapts_opacity_to_keep_text_legible_over_wallpapers() {
        let light = DockAppearance::for_theme(DesktopTheme::Light);
        let dark = DockAppearance::for_theme(DesktopTheme::Dark);

        let light_on_dark_wallpaper = light.opacity_for_wallpaper([8, 12, 24]);
        let dark_on_light_wallpaper = dark.opacity_for_wallpaper([248, 250, 255]);

        assert!(light_on_dark_wallpaper >= light.surface_opacity);
        assert!(dark_on_light_wallpaper >= dark.surface_opacity);
        assert!(light_on_dark_wallpaper <= 1.0);
        assert!(dark_on_light_wallpaper <= 1.0);
        assert!(light.has_required_contrast([8, 12, 24], light_on_dark_wallpaper));
        assert!(dark.has_required_contrast([248, 250, 255], dark_on_light_wallpaper));
    }

    #[test]
    fn matching_wallpaper_does_not_unnecessarily_change_base_opacity() {
        let appearance = DockAppearance::for_theme(DesktopTheme::Dark);
        assert_eq!(
            appearance.opacity_for_wallpaper([32, 32, 32]),
            appearance.surface_opacity
        );
    }

    #[test]
    fn light_and_dark_themes_share_geometry_and_use_canonical_surface_roles() {
        let light = DockAppearance::for_theme(DesktopTheme::Light);
        let dark = DockAppearance::for_theme(DesktopTheme::Dark);

        assert_eq!(light.surface_rgb, [243, 243, 243]);
        assert_eq!(light.text_rgb, [26, 26, 26]);
        assert_eq!(light.secondary_text_rgb, [66, 66, 66]);
        assert_eq!(dark.surface_rgb, [32, 32, 32]);
        assert_eq!(dark.text_rgb, [245, 245, 245]);
        assert_eq!(dark.secondary_text_rgb, [214, 214, 214]);
        assert_eq!(light.corner_radius, 12.0);
        assert_eq!(light.corner_radius, dark.corner_radius);
        assert!((light.surface_opacity - 0.78).abs() < 0.01);
        assert_eq!(light.surface_opacity, dark.surface_opacity);
    }
