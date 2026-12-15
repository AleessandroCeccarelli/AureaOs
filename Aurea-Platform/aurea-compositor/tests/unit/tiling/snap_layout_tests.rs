// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/tiling/snap_layout.rs.
use super::*;

    fn output() -> TileRect {
        TileRect::new(100, 50, 1920, 1080).unwrap()
    }

    #[test]
    fn visible_picker_cards_map_to_their_depicted_presets() {
        assert_eq!(
            snap_layout_preset_at(60.0, 70.0),
            Some(SnapLayoutPreset::TwoColumns)
        );
        assert_eq!(
            snap_layout_preset_at(140.0, 70.0),
            Some(SnapLayoutPreset::TwoColumnsPrimary)
        );
        assert_eq!(
            snap_layout_preset_at(220.0, 70.0),
            Some(SnapLayoutPreset::ThreeColumns)
        );
        assert_eq!(
            snap_layout_preset_at(60.0, 120.0),
            Some(SnapLayoutPreset::ThreeAreas)
        );
        assert_eq!(
            snap_layout_preset_at(140.0, 120.0),
            Some(SnapLayoutPreset::FourAreas)
        );
        assert_eq!(
            snap_layout_preset_at(220.0, 120.0),
            Some(SnapLayoutPreset::ThreeColumnsPrimary)
        );
        assert_eq!(snap_layout_preset_at(100.0, 70.0), None);
        assert_eq!(snap_layout_preset_at(f32::NAN, 90.0), None);
    }

    #[test]
    fn two_column_layout_uses_a_half_width_primary_zone() {
        let zone = SnapLayoutPreset::TwoColumns
            .primary_zone(output(), 8)
            .unwrap();
        assert_eq!(zone.x, 108);
        assert_eq!(zone.y, 58);
        assert_eq!(zone.width, 948);
        assert_eq!(zone.height, 1064);
    }

    #[test]
    fn weighted_two_column_layout_uses_a_two_to_one_split() {
        let zones = SnapLayoutPreset::TwoColumnsPrimary
            .zones(output(), 8)
            .unwrap();
        assert_eq!(zones.len(), 2);
        assert!(zones[0].width > zones[1].width);
        assert_eq!(zones[0].height, zones[1].height);
    }

    #[test]
    fn three_column_layout_exposes_three_equal_width_zones() {
        let zones = SnapLayoutPreset::ThreeColumns.zones(output(), 8).unwrap();
        assert_eq!(zones.len(), 3);
        assert!(zones.iter().all(|zone| zone.height == zones[0].height));
        assert!(zones[0].width.abs_diff(zones[1].width) <= 1);
        assert!(zones[1].width.abs_diff(zones[2].width) <= 1);
    }

    #[test]
    fn three_column_primary_layout_centers_the_wide_zone() {
        let zones = SnapLayoutPreset::ThreeColumnsPrimary
            .zones(output(), 8)
            .unwrap();
        assert_eq!(zones.len(), 3);
        assert!(zones[1].width > zones[0].width);
        assert_eq!(zones[0].width, zones[2].width);
    }

    #[test]
    fn three_area_layout_uses_a_wide_primary_column() {
        let zone = SnapLayoutPreset::ThreeAreas
            .primary_zone(output(), 8)
            .unwrap();
        assert_eq!(zone.x, 108);
        assert_eq!(zone.y, 58);
        assert_eq!(zone.width, 1264);
        assert_eq!(zone.height, 1064);
        assert!(
            zone.width
                > SnapLayoutPreset::TwoColumns
                    .primary_zone(output(), 8)
                    .unwrap()
                    .width
        );
    }

    #[test]
    fn four_area_preset_uses_the_upper_left_quadrant() {
        let zone = SnapLayoutPreset::FourAreas
            .primary_zone(output(), 8)
            .unwrap();
        assert_eq!(zone.x, 108);
        assert_eq!(zone.y, 58);
        assert_eq!(
            zone.width,
            SnapLayoutPreset::TwoColumns
                .primary_zone(output(), 8)
                .unwrap()
                .width
        );
        assert!(
            zone.height
                < SnapLayoutPreset::TwoColumns
                    .primary_zone(output(), 8)
                    .unwrap()
                    .height
        );
    }

    #[test]
    fn exposes_all_two_column_zones_without_overlap() {
        let zones = SnapLayoutPreset::TwoColumns.zones(output(), 8).unwrap();
        assert_eq!(zones.len(), 2);
        assert_eq!(zones[0].x, 108);
        assert_eq!(zones[1].x, zones[0].x + zones[0].width + 8);
        assert_eq!(zones[1].x + zones[1].width, 2012);
        assert_eq!(zones[0].height, zones[1].height);
    }

    #[test]
    fn exposes_three_area_primary_and_stacked_secondary_zones() {
        let zones = SnapLayoutPreset::ThreeAreas.zones(output(), 8).unwrap();
        assert_eq!(zones.len(), 3);
        assert_eq!(zones[0].width, 1264);
        assert_eq!(zones[1].x, zones[2].x);
        assert_eq!(zones[1].y, zones[0].y);
        assert_eq!(zones[2].y, zones[1].y + zones[1].height + 8);
        assert_eq!(zones[2].y + zones[2].height, 1122);
    }

    #[test]
    fn exposes_four_quadrants_in_reading_order() {
        let zones = SnapLayoutPreset::FourAreas.zones(output(), 8).unwrap();
        assert_eq!(zones.len(), 4);
        assert_eq!(zones[0].x, zones[2].x);
        assert_eq!(zones[1].x, zones[3].x);
        assert_eq!(zones[0].y, zones[1].y);
        assert_eq!(zones[2].y, zones[3].y);
        assert!(zones[1].x > zones[0].x);
        assert!(zones[2].y > zones[0].y);
    }

    #[test]
    fn rejects_output_too_small_for_positive_snap_geometry() {
        assert!(
            SnapLayoutPreset::FourAreas
                .primary_zone(
                    TileRect {
                        x: 0,
                        y: 0,
                        width: 12,
                        height: 12
                    },
                    8
                )
                .is_none()
        );
    }
