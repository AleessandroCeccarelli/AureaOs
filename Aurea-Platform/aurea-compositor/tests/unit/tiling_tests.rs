// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/tiling.rs.
use super::*;

    fn area() -> TileRect {
        TileRect::new(0, 0, 1920, 1080).unwrap()
    }

    fn automatic_config() -> TilingConfig {
        TilingConfig {
            mode: TilingMode::Automatic,
            ..TilingConfig::default()
        }
    }

    #[test]
    fn one_window_uses_the_inset_work_area() {
        let layout = automatic_layout(area(), &[7], automatic_config());
        assert_eq!(
            layout,
            vec![TileAssignment {
                window: 7,
                rect: TileRect {
                    x: 8,
                    y: 8,
                    width: 1904,
                    height: 1064
                },
            }]
        );
    }

    #[test]
    fn two_windows_respect_master_ratio_and_gap() {
        let layout = automatic_layout(
            area(),
            &[1, 2],
            TilingConfig {
                mode: TilingMode::Manual,
                axis: SplitAxis::Horizontal,
                master_ratio: SplitRatio::new(600).unwrap(),
                ..TilingConfig::default()
            },
        );
        assert_eq!(layout.len(), 2);
        assert_eq!(layout[0].rect.x, 8);
        assert_eq!(
            layout[1].rect.x,
            layout[0].rect.x + layout[0].rect.width + 8
        );
        assert_eq!(layout[0].rect.width, 1137);
    }

    #[test]
    fn automatic_master_ratio_adapts_to_common_monitor_aspect_ratios() {
        let four_three = TileRect::new(0, 0, 1440, 1080).unwrap();
        let sixteen_nine = TileRect::new(0, 0, 1920, 1080).unwrap();
        let twenty_one_nine = TileRect::new(2520, 0, 2520, 1080).unwrap();

        assert_eq!(automatic_master_ratio(four_three).per_mille(), 500);
        assert_eq!(automatic_master_ratio(sixteen_nine).per_mille(), 600);
        assert_eq!(automatic_master_ratio(twenty_one_nine).per_mille(), 650);
    }

    #[test]
    fn automatic_mode_adapts_split_direction_to_output_shape() {
        let landscape = automatic_layout(area(), &[1, 2], automatic_config());
        assert!(landscape[1].rect.x > landscape[0].rect.x);

        let portrait_area = TileRect::new(0, 0, 900, 1600).unwrap();
        let portrait = automatic_layout(portrait_area, &[1, 2], automatic_config());
        assert!(portrait[1].rect.y > portrait[0].rect.y);
    }

    #[test]
    fn manual_mode_uses_the_selected_split_direction_and_ratio() {
        let layout = automatic_layout(
            area(),
            &[1, 2],
            TilingConfig {
                mode: TilingMode::Manual,
                axis: SplitAxis::Vertical,
                master_ratio: SplitRatio::new(650).unwrap(),
                ..automatic_config()
            },
        );
        assert!(layout[1].rect.y > layout[0].rect.y);
        assert_eq!(layout[0].rect.height, 686);
    }

    #[test]
    fn floating_mode_does_not_assign_geometry() {
        let layout = automatic_layout(
            area(),
            &[1, 2, 3],
            TilingConfig {
                mode: TilingMode::Floating,
                ..TilingConfig::default()
            },
        );
        assert!(layout.is_empty());
    }

    #[test]
    fn stacking_mode_overlaps_windows_without_changing_their_order() {
        let ids = [3, 1, 2];
        let layout = automatic_layout(
            area(),
            &ids,
            TilingConfig {
                mode: TilingMode::Stacking,
                ..TilingConfig::default()
            },
        );
        assert_eq!(
            layout.iter().map(|tile| tile.window).collect::<Vec<_>>(),
            ids
        );
        assert!(layout.iter().all(|tile| tile.rect == layout[0].rect));
    }

    #[test]
    fn empty_or_too_small_work_areas_are_safe() {
        assert!(
            automatic_layout(
                TileRect {
                    x: 0,
                    y: 0,
                    width: 0,
                    height: 10
                },
                &[1],
                TilingConfig::default()
            )
            .is_empty()
        );
        assert!(
            automatic_layout(
                TileRect {
                    x: 0,
                    y: 0,
                    width: 12,
                    height: 12
                },
                &[1],
                TilingConfig::default()
            )
            .is_empty()
        );
    }

    #[test]
    fn ratios_outside_the_safe_range_are_rejected() {
        assert!(SplitRatio::new(99).is_none());
        assert!(SplitRatio::new(901).is_none());
        assert_eq!(SplitRatio::new(650).unwrap().per_mille(), 650);
    }

    #[test]
    fn recursive_layout_keeps_all_windows_when_space_allows() {
        let ids = [10, 11, 12, 13, 14];
        let layout = automatic_layout(area(), &ids, automatic_config());
        assert_eq!(
            layout.iter().map(|tile| tile.window).collect::<Vec<_>>(),
            ids
        );
        assert!(
            layout
                .iter()
                .all(|tile| tile.rect.width > 0 && tile.rect.height > 0)
        );
    }
