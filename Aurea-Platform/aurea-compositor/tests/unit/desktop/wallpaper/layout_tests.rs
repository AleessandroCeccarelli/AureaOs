// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/desktop/wallpaper/layout.rs.
use super::{WallpaperFitMode, WallpaperLayout};

    #[test]
    fn fill_crops_wide_source_to_output_aspect_ratio() {
        let layout =
            WallpaperLayout::calculate(4000, 2000, 1920, 1080, WallpaperFitMode::Fill).unwrap();

        assert_eq!(layout.source().x(), 222);
        assert_eq!(layout.source().y(), 0);
        assert_eq!(layout.source().width(), 3555);
        assert_eq!(layout.source().height(), 2000);
        assert_eq!(layout.destination().width(), 1920);
        assert_eq!(layout.destination().height(), 1080);
    }

    #[test]
    fn fit_keeps_the_complete_image_and_centers_it() {
        let layout =
            WallpaperLayout::calculate(4000, 2000, 1920, 1080, WallpaperFitMode::Fit).unwrap();

        assert_eq!(layout.source().width(), 4000);
        assert_eq!(layout.source().height(), 2000);
        assert_eq!(layout.destination().x(), 0);
        assert_eq!(layout.destination().y(), 60);
        assert_eq!(layout.destination().width(), 1920);
        assert_eq!(layout.destination().height(), 960);
    }

    #[test]
    fn stretch_uses_the_entire_source_and_output() {
        let layout =
            WallpaperLayout::calculate(800, 600, 1920, 1080, WallpaperFitMode::Stretch).unwrap();

        assert_eq!(layout.source().width(), 800);
        assert_eq!(layout.source().height(), 600);
        assert_eq!(layout.destination().x(), 0);
        assert_eq!(layout.destination().y(), 0);
        assert_eq!(layout.destination().width(), 1920);
        assert_eq!(layout.destination().height(), 1080);
    }

    #[test]
    fn center_keeps_native_size_and_can_extend_past_output_edges() {
        let layout =
            WallpaperLayout::calculate(2560, 1440, 1920, 1080, WallpaperFitMode::Center).unwrap();

        assert_eq!(layout.destination().x(), -320);
        assert_eq!(layout.destination().y(), -180);
        assert_eq!(layout.destination().width(), 2560);
        assert_eq!(layout.destination().height(), 1440);
    }

    #[test]
    fn intersection_clips_a_centered_image_to_output_bounds() {
        let centered = WallpaperLayout::calculate(2560, 1440, 1920, 1080, WallpaperFitMode::Center)
            .unwrap()
            .destination();
        let output = super::WallpaperPixelRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };

        let visible = centered.intersection(output).unwrap();

        assert_eq!(visible.x(), 0);
        assert_eq!(visible.y(), 0);
        assert_eq!(visible.width(), 1920);
        assert_eq!(visible.height(), 1080);
    }

    #[test]
    fn intersection_returns_none_for_disjoint_rectangles() {
        let first = super::WallpaperPixelRect {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        };
        let second = super::WallpaperPixelRect {
            x: 100,
            y: 0,
            width: 100,
            height: 100,
        };

        assert!(first.intersection(second).is_none());
    }

    #[test]
    fn zero_sized_images_or_outputs_are_rejected() {
        assert!(WallpaperLayout::calculate(0, 100, 1920, 1080, WallpaperFitMode::Fill).is_none());
        assert!(WallpaperLayout::calculate(100, 100, 0, 1080, WallpaperFitMode::Fit).is_none());
    }
