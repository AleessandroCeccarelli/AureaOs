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
            SnapLayoutPreset::ThreeColumnsPrimary => SettingsText::SnapLayoutThreeColumnsPrimary,
        }
    }

    /// Stable localization key for assistive technology and keyboard help.
    pub const fn accessible_name_text(self) -> SettingsText {
        match self.preset {
            SnapLayoutPreset::TwoColumns => SettingsText::SnapLayoutTwoColumnsDescription,
            SnapLayoutPreset::TwoColumnsPrimary => {
                SettingsText::SnapLayoutTwoColumnsPrimaryDescription
            }
            SnapLayoutPreset::ThreeColumns => SettingsText::SnapLayoutThreeColumnsDescription,
            SnapLayoutPreset::ThreeAreas => SettingsText::SnapLayoutThreeAreasDescription,
            SnapLayoutPreset::FourAreas => SettingsText::SnapLayoutFourAreasDescription,
            SnapLayoutPreset::ThreeColumnsPrimary => {
                SettingsText::SnapLayoutThreeColumnsPrimaryDescription
            }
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
#[path = "../../tests/unit/tiling/snap_bar_tests.rs"]
mod tests;
