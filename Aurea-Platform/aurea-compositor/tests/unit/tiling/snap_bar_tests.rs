// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/tiling/snap_bar.rs.
use super::*;

    fn output() -> TileRect {
        TileRect::new(0, 0, 1920, 1080).unwrap()
    }

    #[test]
    fn bar_is_centered_near_the_top_and_contains_six_cards() {
        let bar = SnapBarLayout::centered_at_top(output(), 24, 12).unwrap();
        assert_eq!(bar.bounds.x, (1920 - bar.bounds.width) / 2);
        assert_eq!(bar.bounds.y, 24);
        assert_eq!(bar.cards.len(), 6);
        assert!(bar.cards[0].rect.x < bar.cards[1].rect.x);
        assert!(bar.cards[1].rect.x < bar.cards[2].rect.x);
        assert!(bar.cards[3].rect.y > bar.cards[0].rect.y);
        assert_eq!(bar.cards[0].preset, SnapLayoutPreset::TwoColumns);
        assert_eq!(bar.cards[5].preset, SnapLayoutPreset::ThreeColumnsPrimary);
    }

    #[test]
    fn hit_testing_returns_the_matching_layout_preset() {
        let bar = SnapBarLayout::centered_at_top(output(), 24, 12).unwrap();
        for card in bar.cards {
            let center = (
                f64::from(card.rect.x) + f64::from(card.rect.width) / 2.0,
                f64::from(card.rect.y) + f64::from(card.rect.height) / 2.0,
            );
            assert_eq!(bar.preset_at(center), Some(card.preset));
        }
    }

    #[test]
    fn selected_card_resolves_geometry_against_its_own_output() {
        let output = TileRect::new(1920, 0, 1920, 1080).unwrap();
        let bar = SnapBarLayout::centered_at_top(output, 24, 12).unwrap();
        let card = bar.cards[1].rect;
        let center = (
            f64::from(card.x) + f64::from(card.width) / 2.0,
            f64::from(card.y) + f64::from(card.height) / 2.0,
        );

        let (preset, zone) = bar.primary_zone_at(center, 8).unwrap();
        assert_eq!(preset, SnapLayoutPreset::TwoColumnsPrimary);
        assert_eq!(zone.x, output.x + 8);
        assert_eq!(zone.y, output.y + 8);
        assert_eq!(zone.width, 1264);
    }

    #[test]
    fn cards_expose_stable_localization_keys_for_labels_and_accessibility() {
        use aurea_human_interfaces::localization::Locale;

        let bar = SnapBarLayout::centered_at_top(output(), 24, 12).unwrap();
        let labels: Vec<_> = bar.cards.iter().map(|card| card.label_text()).collect();
        let accessible: Vec<_> = bar
            .cards
            .iter()
            .map(|card| card.accessible_name_text())
            .collect();

        assert_eq!(
            labels,
            [
                SettingsText::SnapLayoutTwoColumns,
                SettingsText::SnapLayoutTwoColumnsPrimary,
                SettingsText::SnapLayoutThreeColumns,
                SettingsText::SnapLayoutThreeAreas,
                SettingsText::SnapLayoutFourAreas,
                SettingsText::SnapLayoutThreeColumnsPrimary,
            ]
        );
        assert_eq!(
            accessible,
            [
                SettingsText::SnapLayoutTwoColumnsDescription,
                SettingsText::SnapLayoutTwoColumnsPrimaryDescription,
                SettingsText::SnapLayoutThreeColumnsDescription,
                SettingsText::SnapLayoutThreeAreasDescription,
                SettingsText::SnapLayoutFourAreasDescription,
                SettingsText::SnapLayoutThreeColumnsPrimaryDescription,
            ]
        );
        for locale in Locale::SUPPORTED {
            assert!(
                labels
                    .iter()
                    .all(|message| !message.resolve(locale).is_empty())
            );
            assert!(
                accessible
                    .iter()
                    .all(|message| !message.resolve(locale).is_empty())
            );
        }
        assert_eq!(
            SettingsText::SnapLayoutThreeColumns.resolve(Locale::EnglishUnitedStates),
            "3 columns"
        );
        assert_eq!(
            SettingsText::SnapLayoutThreeColumns.resolve(Locale::Italian),
            "3 colonne"
        );
    }

    #[test]
    fn keyboard_selection_moves_across_the_six_cards_in_visual_order() {
        let bar = SnapBarLayout::centered_at_top(output(), 24, 12).unwrap();
        assert_eq!(bar.move_selection(None, 0, 0), SnapLayoutPreset::TwoColumns);
        assert_eq!(
            bar.move_selection(Some(SnapLayoutPreset::TwoColumns), 1, 0),
            SnapLayoutPreset::TwoColumnsPrimary
        );
        assert_eq!(
            bar.move_selection(Some(SnapLayoutPreset::ThreeColumns), 1, 0),
            SnapLayoutPreset::TwoColumns
        );
        assert_eq!(
            bar.move_selection(Some(SnapLayoutPreset::TwoColumns), 0, 1),
            SnapLayoutPreset::ThreeAreas
        );
        assert_eq!(
            bar.move_selection(Some(SnapLayoutPreset::FourAreas), 0, 1),
            SnapLayoutPreset::FourAreas
        );
        assert_eq!(
            bar.move_selection(Some(SnapLayoutPreset::ThreeColumnsPrimary), 0, -1),
            SnapLayoutPreset::ThreeColumns
        );
    }

    #[test]
    fn pointer_outside_cards_does_not_resolve_a_drop_zone() {
        let bar = SnapBarLayout::centered_at_top(output(), 24, 12).unwrap();
        assert!(bar.primary_zone_at((0.0, 0.0), 8).is_none());
    }

    #[test]
    fn hit_testing_rejects_gaps_and_non_finite_positions() {
        let bar = SnapBarLayout::centered_at_top(output(), 24, 12).unwrap();
        assert!(bar.preset_at((f64::NAN, 40.0)).is_none());
        assert!(bar.preset_at((0.0, 0.0)).is_none());
    }

    #[test]
    fn narrow_or_short_outputs_do_not_produce_an_unusable_bar() {
        assert!(
            SnapBarLayout::centered_at_top(TileRect::new(0, 0, 360, 240).unwrap(), 24, 12)
                .is_none()
        );
    }
