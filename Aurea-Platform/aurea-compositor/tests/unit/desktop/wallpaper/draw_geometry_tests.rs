// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/desktop/wallpaper/draw_geometry.rs.
use super::WallpaperDrawGeometry;
    use crate::desktop::{WallpaperFitMode, WallpaperLayout};

    fn geometry(
        source: (u32, u32),
        output: (u32, u32),
        mode: WallpaperFitMode,
    ) -> WallpaperDrawGeometry {
        let layout =
            WallpaperLayout::calculate(source.0, source.1, output.0, output.1, mode).unwrap();
        WallpaperDrawGeometry::for_output(layout, source.0, source.1, output.0, output.1).unwrap()
    }

    #[test]
    fn uv_push_constants_follow_the_shader_vec4_order() {
        let uv = super::WallpaperUvRect {
            min: [0.1, 0.2],
            max: [0.8, 0.9],
        };
        let bytes = uv.to_push_constant_bytes();
        let values = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|chunk| f32::from_ne_bytes(*chunk))
            .collect::<Vec<_>>();
        assert_eq!(values, vec![0.1, 0.2, 0.8, 0.9]);
    }

    #[test]
    fn fill_maps_the_center_crop_to_the_complete_output() {
        let draw = geometry((4000, 2000), (1920, 1080), WallpaperFitMode::Fill);

        assert_eq!(draw.destination().x(), 0);
        assert_eq!(draw.destination().y(), 0);
        assert_eq!(draw.destination().width(), 1920);
        assert_eq!(draw.destination().height(), 1080);
        assert!((draw.uv().min()[0] - 0.0555).abs() < 0.001);
        assert!((draw.uv().max()[0] - 0.9445).abs() < 0.001);
        assert_eq!(draw.uv().min()[1], 0.0);
        assert_eq!(draw.uv().max()[1], 1.0);
    }

    #[test]
    fn fit_keeps_full_source_and_returns_letterboxed_destination() {
        let draw = geometry((4000, 2000), (1920, 1080), WallpaperFitMode::Fit);

        assert_eq!(draw.destination().y(), 60);
        assert_eq!(draw.destination().height(), 960);
        assert_eq!(draw.uv().min(), [0.0, 0.0]);
        assert_eq!(draw.uv().max(), [1.0, 1.0]);
    }

    #[test]
    fn stretch_uses_full_source_and_output() {
        let draw = geometry((800, 600), (1920, 1080), WallpaperFitMode::Stretch);

        assert_eq!(draw.destination().width(), 1920);
        assert_eq!(draw.destination().height(), 1080);
        assert_eq!(draw.uv().min(), [0.0, 0.0]);
        assert_eq!(draw.uv().max(), [1.0, 1.0]);
    }

    #[test]
    fn center_clipping_adjusts_uvs_without_negative_destination() {
        let draw = geometry((2560, 1440), (1920, 1080), WallpaperFitMode::Center);

        assert_eq!(draw.destination().x(), 0);
        assert_eq!(draw.destination().y(), 0);
        assert_eq!(draw.destination().width(), 1920);
        assert_eq!(draw.destination().height(), 1080);
        assert!((draw.uv().min()[0] - 0.125).abs() < f32::EPSILON);
        assert!((draw.uv().max()[0] - 0.875).abs() < f32::EPSILON);
        assert!((draw.uv().min()[1] - 0.125).abs() < f32::EPSILON);
        assert!((draw.uv().max()[1] - 0.875).abs() < f32::EPSILON);
    }

    #[test]
    fn fit_returns_none_when_destination_does_not_intersect_output() {
        let layout =
            WallpaperLayout::calculate(100, 100, 1920, 1080, WallpaperFitMode::Fit).unwrap();
        assert!(WallpaperDrawGeometry::for_output(layout, 100, 100, 0, 1080).is_none());
    }
