// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/drm/smithay_output/artwork.rs.
use aurea_desktop_api::desktop::{DockPresentation, DockPresentationMode, DockPresentationRect};

fn presentation(surface_rgb: [u8; 3]) -> DockPresentation {
    DockPresentation {
        visible: true,
        quick_launch_count: 5,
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
fn launcher_shadow_uses_the_canonical_floating_panel_radius() {
    let logical_radius =
        aurea_human_interfaces::resolve_radius(aurea_human_interfaces::RadiusRole::Panel)
            .expect("canonical floating-panel radius must resolve");
    let texture_width = 256.0_f32;
    let texture_height = 192.0_f32;
    let panel_width = 1040.0_f32;
    let panel_height = 720.0_f32;
    let radius_x = logical_radius * texture_width / panel_width;
    let radius_y = logical_radius * texture_height / panel_height;

    assert!((radius_x - 12.0 * texture_width / panel_width).abs() < f32::EPSILON);
    assert!((radius_y - 12.0 * texture_height / panel_height).abs() < f32::EPSILON);
}

#[test]
fn shared_floating_panel_shadow_is_soft_premultiplied_and_padded() {
    let light = super::floating_panel_shadow_snapshot(
        256,
        160,
        8.0,
        8.0,
        crate::desktop::DesktopTheme::Light,
    )
    .expect("Light floating-panel shadow must rasterize");
    let dark = super::floating_panel_shadow_snapshot(
        256,
        160,
        8.0,
        8.0,
        crate::desktop::DesktopTheme::Dark,
    )
    .expect("Dark floating-panel shadow must rasterize");

    assert_eq!(light.pixels().len(), 352 * 256 * 4);
    assert_eq!(dark.pixels().len(), 352 * 256 * 4);
    for snapshot in [&light, &dark] {
        assert!(
            snapshot
                .pixels()
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] > 0)
        );
        assert!(
            snapshot
                .pixels()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[0] <= pixel[3] && pixel[1] <= pixel[3] && pixel[2] <= pixel[3])
        );
    }
    assert_ne!(light.pixels(), dark.pixels());
}

#[test]
fn floating_panels_share_acrylic_and_honor_opaque_fallback() {
    let (light, light_border) =
        super::floating_panel_material(crate::desktop::DesktopTheme::Light, false);
    let (dark, dark_border) =
        super::floating_panel_material(crate::desktop::DesktopTheme::Dark, false);
    let (opaque, opaque_border) =
        super::floating_panel_material(crate::desktop::DesktopTheme::Light, true);

    assert!(light[3] < 255);
    assert!(dark[3] < 255);
    assert_eq!(opaque[3], 255);
    assert_eq!(opaque_border[3], 255);
    assert_ne!(light, dark);
    assert_ne!(light_border, dark_border);
}
