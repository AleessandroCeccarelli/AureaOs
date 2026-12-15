// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/tiling/snap_assist.rs.
use super::*;

    fn output() -> TileRect {
        TileRect::new(0, 0, 1920, 1080).unwrap()
    }

    #[test]
    fn keeps_only_the_unoccupied_two_column_zone() {
        let zones = SnapLayoutPreset::TwoColumns.zones(output(), 8).unwrap();
        let available = unused_zones(SnapLayoutPreset::TwoColumns, output(), 8, &[zones[0]]);
        assert_eq!(available, vec![zones[1]]);
    }

    #[test]
    fn keeps_both_secondary_zones_after_three_area_primary_placement() {
        let zones = SnapLayoutPreset::ThreeAreas.zones(output(), 8).unwrap();
        let available = unused_zones(SnapLayoutPreset::ThreeAreas, output(), 8, &[zones[0]]);
        assert_eq!(available, zones[1..]);
    }

    #[test]
    fn identifies_all_free_quadrants_when_no_window_is_present() {
        let available = unused_zones(SnapLayoutPreset::FourAreas, output(), 8, &[]);
        assert_eq!(available.len(), 4);
    }

    #[test]
    fn ignores_windows_outside_the_zone_and_invalid_rectangles() {
        let zones = SnapLayoutPreset::TwoColumns.zones(output(), 8).unwrap();
        let available = unused_zones(
            SnapLayoutPreset::TwoColumns,
            output(),
            8,
            &[
                TileRect {
                    x: -500,
                    y: -500,
                    width: 100,
                    height: 100,
                },
                TileRect {
                    x: 0,
                    y: 0,
                    width: 0,
                    height: 500,
                },
            ],
        );
        assert_eq!(available, zones);
    }

    #[test]
    fn small_edge_overlap_does_not_hide_a_candidate_zone() {
        let zones = SnapLayoutPreset::TwoColumns.zones(output(), 8).unwrap();
        let available = unused_zones(
            SnapLayoutPreset::TwoColumns,
            output(),
            8,
            &[TileRect {
                x: zones[0].x,
                y: zones[0].y,
                width: zones[0].width / 3,
                height: zones[0].height,
            }],
        );
        assert_eq!(available, zones);
    }

    #[test]
    fn offer_excludes_the_snapped_window_and_windows_on_other_outputs() {
        let zones = SnapLayoutPreset::TwoColumns.zones(output(), 8).unwrap();
        let candidates = [
            SnapAssistWindow {
                id: "snapped".into(),
                bounds: zones[0],
            },
            SnapAssistWindow {
                id: "candidate".into(),
                bounds: TileRect::new(1000, 100, 600, 600).unwrap(),
            },
            SnapAssistWindow {
                id: "other-output".into(),
                bounds: TileRect::new(2200, 100, 600, 600).unwrap(),
            },
        ];

        let offer = SnapAssistOffer::new(
            SnapLayoutPreset::TwoColumns,
            output(),
            8,
            &[zones[0]],
            &candidates,
            "snapped",
        );

        assert_eq!(offer.zones, vec![zones[1]]);
        assert_eq!(offer.windows, vec!["candidate"]);
        assert!(offer.is_actionable());
    }

    #[test]
    fn keyboard_selection_wraps_and_resolves_explicit_placement() {
        let zones = SnapLayoutPreset::FourAreas.zones(output(), 8).unwrap();
        let candidates = [
            SnapAssistWindow {
                id: "first".into(),
                bounds: zones[0],
            },
            SnapAssistWindow {
                id: "second".into(),
                bounds: zones[1],
            },
        ];
        let offer = SnapAssistOffer {
            zones: zones[1..].to_vec(),
            windows: candidates
                .iter()
                .map(|candidate| candidate.id.clone())
                .collect(),
        };
        let mut selection = SnapAssistSelection::first(&offer).unwrap();
        assert_eq!(selection.placement(&offer), Some(("first", zones[1])));
        assert!(selection.move_zone(-1, &offer));
        assert_eq!(selection.zone_index(), 2);
        assert!(selection.move_window(1, &offer));
        assert_eq!(selection.placement(&offer), Some(("second", zones[3])));
        assert!(!selection.move_window(2, &offer));
        assert_eq!(selection.window_index(), 1);
    }

    #[test]
    fn vertical_candidate_navigation_tracks_grid_columns_and_clamps_short_rows() {
        let offer = SnapAssistOffer {
            zones: SnapLayoutPreset::TwoColumns.zones(output(), 8).unwrap(),
            windows: (0..7).map(|index| format!("candidate-{index}")).collect(),
        };
        let mut selection = SnapAssistSelection::first(&offer).unwrap();
        assert!(selection.move_window_vertical(1, 3, &offer));
        assert_eq!(selection.window_index(), 3);
        assert!(selection.move_window_vertical(1, 3, &offer));
        assert_eq!(selection.window_index(), 6);
        assert!(!selection.move_window_vertical(1, 3, &offer));
        assert_eq!(selection.window_index(), 6);
        assert!(selection.move_window_vertical(-1, 3, &offer));
        assert_eq!(selection.window_index(), 3);
    }

    #[test]
    fn pointer_selection_accepts_valid_zone_and_window_indices() {
        let zones = SnapLayoutPreset::FourAreas.zones(output(), 8).unwrap();
        let offer = SnapAssistOffer {
            zones: zones[1..].to_vec(),
            windows: vec!["first".into(), "second".into()],
        };
        let mut selection = SnapAssistSelection::first(&offer).unwrap();

        assert!(selection.select_zone(1, &offer));
        assert_eq!(selection.zone_index(), 1);
        assert!(selection.select_window(1, &offer));
        assert_eq!(selection.window_index(), 1);
        assert!(!selection.select_zone(99, &offer));
        assert!(!selection.select_window(99, &offer));
        assert_eq!(selection.zone_index(), 1);
        assert_eq!(selection.window_index(), 1);
    }

    #[test]
    fn selecting_the_current_pointer_target_does_not_report_a_change() {
        let offer = SnapAssistOffer {
            zones: SnapLayoutPreset::TwoColumns.zones(output(), 8).unwrap(),
            windows: vec!["first".into()],
        };
        let mut selection = SnapAssistSelection::first(&offer).unwrap();

        assert!(!selection.select_zone(0, &offer));
        assert!(!selection.select_window(0, &offer));
    }

    #[test]
    fn reconciliation_preserves_candidate_and_zone_after_another_candidate_disappears() {
        let zones = SnapLayoutPreset::FourAreas.zones(output(), 8).unwrap();
        let previous_offer = SnapAssistOffer {
            zones: zones.clone(),
            windows: vec!["first".into(), "selected".into(), "last".into()],
        };
        let mut previous = SnapAssistSelection::first(&previous_offer).unwrap();
        assert!(previous.select_zone(2, &previous_offer));
        assert!(previous.select_window(1, &previous_offer));

        let next_offer = SnapAssistOffer {
            zones,
            windows: vec!["selected".into(), "last".into()],
        };
        let next = SnapAssistSelection::reconcile(previous, &previous_offer, &next_offer).unwrap();

        assert_eq!(next.zone_index(), 2);
        assert_eq!(next.window_index(), 0);
        assert_eq!(
            next.placement(&next_offer),
            Some(("selected", next_offer.zones[2]))
        );
    }

    #[test]
    fn reconciliation_falls_back_when_the_selected_candidate_disappears() {
        let zones = SnapLayoutPreset::TwoColumns.zones(output(), 8).unwrap();
        let previous_offer = SnapAssistOffer {
            zones: zones.clone(),
            windows: vec!["selected".into(), "remaining".into()],
        };
        let mut previous = SnapAssistSelection::first(&previous_offer).unwrap();
        previous.select_zone(1, &previous_offer);
        let next_offer = SnapAssistOffer {
            zones: zones.clone(),
            windows: vec!["remaining".into()],
        };

        let next = SnapAssistSelection::reconcile(previous, &previous_offer, &next_offer).unwrap();
        assert_eq!(next.zone_index(), 1);
        assert_eq!(next.window_index(), 0);
        assert_eq!(next.placement(&next_offer), Some(("remaining", zones[1])));
    }

    #[test]
    fn selection_cannot_be_created_for_an_empty_offer() {
        let offer = SnapAssistOffer {
            zones: Vec::new(),
            windows: vec!["window".into()],
        };
        assert!(SnapAssistSelection::first(&offer).is_none());
    }

    #[test]
    fn candidate_cards_are_centered_and_never_overlap() {
        let cards = candidate_card_layout(output(), 7);
        assert_eq!(cards.len(), 7);
        let expected_width = 7 * CANDIDATE_CARD_WIDTH + 6 * CANDIDATE_CARD_GAP;
        assert_eq!(cards[0].x, (output().width - expected_width) / 2);
        for (index, card) in cards.iter().enumerate() {
            assert!(card.x >= output().x);
            assert!(card.x.saturating_add(card.width) <= output().x + output().width);
            for other in cards.iter().skip(index + 1) {
                assert!(
                    card.x.saturating_add(card.width) <= other.x
                        || other.x.saturating_add(other.width) <= card.x
                        || card.y.saturating_add(card.height) <= other.y
                        || other.y.saturating_add(other.height) <= card.y
                );
            }
        }
    }

    #[test]
    fn offer_is_not_actionable_without_both_a_zone_and_a_window() {
        let offer = SnapAssistOffer::new(
            SnapLayoutPreset::FourAreas,
            output(),
            8,
            &[],
            &[],
            "snapped",
        );
        assert!(!offer.is_actionable());
    }
    #[test]
    fn candidate_card_grid_remains_bounded_and_non_overlapping_under_stress() {
        let output = TileRect::new(-3440, -200, 3440, 1440).unwrap();

        for count in [1, 2, 3, 7, 12, 24] {
            let cards = candidate_card_layout(output, count);
            assert_eq!(cards.len(), count);

            for (index, card) in cards.iter().enumerate() {
                assert!(card.x >= output.x, "card {index} starts outside output");
                assert!(
                    card.x.saturating_add(card.width) <= output.x.saturating_add(output.width),
                    "card {index} ends outside output"
                );
                for other in cards.iter().skip(index + 1) {
                    assert!(
                        card.x.saturating_add(card.width) <= other.x
                            || other.x.saturating_add(other.width) <= card.x
                            || card.y.saturating_add(card.height) <= other.y
                            || other.y.saturating_add(other.height) <= card.y,
                        "candidate cards overlap at count {count}"
                    );
                }
            }
        }
    }

    #[test]
    fn repeated_keyboard_navigation_never_resolves_outside_the_offer() {
        let offer = SnapAssistOffer {
            zones: SnapLayoutPreset::FourAreas.zones(output(), 8).unwrap(),
            windows: (0..17).map(|index| format!("candidate-{index}")).collect(),
        };
        let mut selection = SnapAssistSelection::first(&offer).unwrap();

        for step in 0..10_000 {
            let zone_delta = if step % 2 == 0 { 1 } else { -1 };
            let window_delta = if step % 3 == 0 { -1 } else { 1 };
            selection.move_zone(zone_delta, &offer);
            selection.move_window(window_delta, &offer);

            let (window, zone) = selection.placement(&offer).unwrap();
            assert!(offer.windows.iter().any(|candidate| candidate == window));
            assert!(offer.zones.contains(&zone));
            assert!(selection.zone_index() < offer.zones.len());
            assert!(selection.window_index() < offer.windows.len());
        }
    }
