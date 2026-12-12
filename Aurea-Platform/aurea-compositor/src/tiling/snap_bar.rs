// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure geometry for the drag-activated Snap Bar.
//!
//! The compositor can render these zones and use the same rectangles for
//! pointer hit testing, keeping visual selection aligned with interaction.

use super::{TileRect, snap_layout::SnapLayoutPreset};
use aurea_human_interfaces::localization::SettingsText;

/// One selectable layout card in the Snap Bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapBarCard {
    pub preset: SnapLayoutPreset,
    pub rect: TileRect,
}

impl SnapBarCard {
    /// Stable localization key for the compact label shown on the card.
    pub const fn label_text(self) -> SettingsText {
        match self.preset {
            SnapLayoutPreset::TwoColumns => SettingsText::SnapLayoutTwoColumns,
            SnapLayoutPreset::TwoColumnsPrimary => SettingsText::SnapLayoutTwoColumnsPrimary,
            SnapLayoutPreset::ThreeColumns => SettingsText::SnapLayoutThreeColumns,
            SnapLayoutPreset::ThreeAreas => SettingsText::SnapLayoutThreeAreas,
            SnapLayoutPreset::FourAreas => SettingsText::SnapLayoutFourAreas,
            SnapLayoutPreset::ThreeColumnsPrimary => {
                SettingsText::SnapLayoutThreeColumnsPrimary
            },
        }
    }

    /// Stable localization key for assistive technology and keyboard help.
    pub const fn accessible_name_text(self) -> SettingsText {
        match self.preset {
            SnapLayoutPreset::TwoColumns => SettingsText::SnapLayoutTwoColumnsDescription,
            SnapLayoutPreset::TwoColumnsPrimary => {
                SettingsText::SnapLayoutTwoColumnsPrimaryDescription
            },
            SnapLayoutPreset::ThreeColumns => SettingsText::SnapLayoutThreeColumnsDescription,
            SnapLayoutPreset::ThreeAreas => SettingsText::SnapLayoutThreeAreasDescription,
            SnapLayoutPreset::FourAreas => SettingsText::SnapLayoutFourAreasDescription,
            SnapLayoutPreset::ThreeColumnsPrimary => {
                SettingsText::SnapLayoutThreeColumnsPrimaryDescription
            },
        }
    }
}

/// Output-local Snap Bar placement and its selectable cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapBarLayout {
    /// Full logical output bounds used to calculate the selected preset.
    pub output: TileRect,
    /// Global logical bounds occupied by the floating bar.
    pub bounds: TileRect,
    pub cards: [SnapBarCard; 6],
}

impl SnapBarLayout {
    /// Places a six-layout, two-row Snap Bar at the top center of an output.
    ///
    /// The bar scales down on narrow outputs and returns no layout when there
    /// is insufficient space for three usable cards.
    pub fn centered_at_top(output: TileRect, margin: i32, gap: i32) -> Option<Self> {
        if output.width <= 0 || output.height <= 0 {
            return None;
        }
        let margin = margin.clamp(0, 64);
        let gap = gap.clamp(4, 24);
        let width = output
            .width
            .saturating_sub(margin.saturating_mul(2))
            .min(900);
        let height = 204.min(output.height.saturating_sub(margin));
        if width < 3 * 120 + 2 * gap || height < 184 {
            return None;
        }

        let x = output.x.saturating_add((output.width - width) / 2);
        let y = output.y.saturating_add(margin);
        let card_width = (width - 2 * gap) / 3;
        let card_height = (height - 24 - gap) / 2;
        let presets = [
            SnapLayoutPreset::TwoColumns,
            SnapLayoutPreset::TwoColumnsPrimary,
            SnapLayoutPreset::ThreeColumns,
            SnapLayoutPreset::ThreeAreas,
            SnapLayoutPreset::FourAreas,
            SnapLayoutPreset::ThreeColumnsPrimary,
        ];
        let cards = std::array::from_fn(|index| {
            let column = index % 3;
            let row = index / 3;
            let card_x = x + column as i32 * (card_width + gap);
            let card_y = y + 12 + row as i32 * (card_height + gap);
            SnapBarCard {
                preset: presets[index],
                rect: TileRect::new(card_x, card_y, card_width, card_height)
                    .expect("validated Snap Bar card dimensions are positive"),
            }
        });

        Some(Self {
            output,
            bounds: TileRect::new(x, y, width, height)?,
            cards,
        })
    }

    /// Moves keyboard focus through the six cards in their visual 3×2 order.
    /// Horizontal movement stays within a row; vertical movement keeps the column.
    pub fn move_selection(
        &self,
        selected: Option<SnapLayoutPreset>,
        horizontal: isize,
        vertical: isize,
    ) -> SnapLayoutPreset {
        let current = selected
            .and_then(|preset| self.cards.iter().position(|card| card.preset == preset))
            .unwrap_or(0);
        let row = current / 3;
        let column = current % 3;
        let next_column = (column as isize + horizontal).rem_euclid(3) as usize;
        let next_row = (row as isize + vertical).clamp(0, 1) as usize;
        self.cards[next_row * 3 + next_column].preset
    }

    /// Resolves a pointer sample to the selected preset and its primary zone.
    ///
    /// The same output snapshot used to position the bar is retained here, so
    /// the drop path cannot accidentally calculate geometry against another
    /// monitor when the pointer crosses an output boundary.
    pub fn primary_zone_at(
        &self,
        pointer: (f64, f64),
        gap: i32,
    ) -> Option<(SnapLayoutPreset, TileRect)> {
        let preset = self.preset_at(pointer)?;
        Some((preset, preset.primary_zone(self.output, gap)?))
    }

    /// Returns the preset under a pointer in global logical coordinates.
    pub fn preset_at(&self, pointer: (f64, f64)) -> Option<SnapLayoutPreset> {
        if !pointer.0.is_finite() || !pointer.1.is_finite() {
            return None;
        }
        self.cards.iter().find_map(|card| {
            let right = card.rect.x.saturating_add(card.rect.width);
            let bottom = card.rect.y.saturating_add(card.rect.height);
            (pointer.0 >= f64::from(card.rect.x)
                && pointer.0 < f64::from(right)
                && pointer.1 >= f64::from(card.rect.y)
                && pointer.1 < f64::from(bottom))
            .then_some(card.preset)
        })
    }
}

#[cfg(test)]
mod tests {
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
        assert_eq!(
            bar.move_selection(None, 0, 0),
            SnapLayoutPreset::TwoColumns
        );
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
}
