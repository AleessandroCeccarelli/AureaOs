// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Geometry for explicit Snap Layout presets.
//!
//! This module is independent from Smithay and window state. The compositor
//! applies the returned primary zone to the selected toplevel; unused zones
//! remain available for later explicit Snap Assist placement.

use super::TileRect;

/// Shared logical artwork aspect ratio for the native Snap Layout picker.
pub const SNAP_LAYOUT_PANEL_WIDTH_RATIO: i32 = 66;
pub const SNAP_LAYOUT_PANEL_HEIGHT_RATIO: i32 = 40;

/// Returns the native picker rectangle in output-local logical coordinates.
pub fn snap_layout_panel_rect(output_width: i32, output_height: i32) -> Option<super::TileRect> {
    if output_width <= 0 || output_height <= 0 {
        return None;
    }
    let panel_width = output_width
        .saturating_mul(SNAP_LAYOUT_PANEL_WIDTH_RATIO)
        .saturating_div(100)
        .min(1100)
        .max(1);
    let panel_height = panel_width
        .saturating_mul(SNAP_LAYOUT_PANEL_HEIGHT_RATIO)
        .saturating_div(SNAP_LAYOUT_PANEL_WIDTH_RATIO)
        .min(output_height.saturating_sub(32).max(1));
    let left = output_width.saturating_sub(panel_width) / 2;
    let top = 24_i32.min(output_height.saturating_sub(panel_height).max(0));
    super::TileRect::new(left, top, panel_width, panel_height)
}

/// One visible Snap Layout card and the preset its diagram represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapLayoutCard {
    /// Artwork-local bounds in the 256×160 picker coordinate space.
    pub bounds: (i32, i32, i32, i32),
    /// Exact placement preset selected by this card.
    pub preset: SnapLayoutPreset,
}

/// The picker cards are the single source of truth for artwork and hit testing.
pub const SNAP_LAYOUT_CARDS: [SnapLayoutCard; 6] = [
    SnapLayoutCard {
        bounds: (24, 48, 96, 92),
        preset: SnapLayoutPreset::TwoColumns,
    },
    SnapLayoutCard {
        bounds: (104, 48, 176, 92),
        preset: SnapLayoutPreset::TwoColumnsPrimary,
    },
    SnapLayoutCard {
        bounds: (184, 48, 256, 92),
        preset: SnapLayoutPreset::ThreeColumns,
    },
    SnapLayoutCard {
        bounds: (24, 98, 96, 142),
        preset: SnapLayoutPreset::ThreeAreas,
    },
    SnapLayoutCard {
        bounds: (104, 98, 176, 142),
        preset: SnapLayoutPreset::FourAreas,
    },
    SnapLayoutCard {
        bounds: (184, 98, 256, 142),
        preset: SnapLayoutPreset::ThreeColumnsPrimary,
    },
];

/// Resolves a picker card directly to its preset from artwork-local coordinates.
pub fn snap_layout_preset_at(x: f32, y: f32) -> Option<SnapLayoutPreset> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    SNAP_LAYOUT_CARDS.iter().find_map(|card| {
        let (left, top, right, bottom) = card.bounds;
        ((left as f32..right as f32).contains(&x) && (top as f32..bottom as f32).contains(&y))
            .then_some(card.preset)
    })
}

/// A layout offered by the native Snap picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapLayoutPreset {
    TwoColumns,
    TwoColumnsPrimary,
    ThreeColumns,
    ThreeAreas,
    FourAreas,
    ThreeColumnsPrimary,
}

impl SnapLayoutPreset {
    /// Returns every placement zone in visual order (left-to-right, top-to-bottom).
    ///
    /// The first zone is always the primary zone used by the initial Snap
    /// placement. Remaining zones are candidates for explicit Snap Assist.
    pub fn zones(self, output: TileRect, gap: i32) -> Option<Vec<TileRect>> {
        if output.width <= 0 || output.height <= 0 {
            return None;
        }
        let gap = gap.clamp(0, 128);
        let inner = TileRect::new(
            output.x.saturating_add(gap),
            output.y.saturating_add(gap),
            output.width.saturating_sub(gap.saturating_mul(2)),
            output.height.saturating_sub(gap.saturating_mul(2)),
        )?;

        let zones = match self {
            Self::TwoColumns => {
                let available = inner.width.saturating_sub(gap);
                let leading = available / 2;
                let trailing = available.saturating_sub(leading);
                vec![
                    TileRect::new(inner.x, inner.y, leading, inner.height)?,
                    TileRect::new(
                        inner.x.saturating_add(leading).saturating_add(gap),
                        inner.y,
                        trailing,
                        inner.height,
                    )?,
                ]
            }
            Self::TwoColumnsPrimary => {
                let available = inner.width.saturating_sub(gap);
                let primary = available.saturating_mul(2) / 3;
                let secondary = available.saturating_sub(primary);
                vec![
                    TileRect::new(inner.x, inner.y, primary, inner.height)?,
                    TileRect::new(
                        inner.x.saturating_add(primary).saturating_add(gap),
                        inner.y,
                        secondary,
                        inner.height,
                    )?,
                ]
            }
            Self::ThreeColumns => {
                let available = inner.width.saturating_sub(gap.saturating_mul(2));
                let first = available / 3;
                let second = available / 3;
                let third = available.saturating_sub(first).saturating_sub(second);
                let second_x = inner.x.saturating_add(first).saturating_add(gap);
                let third_x = second_x.saturating_add(second).saturating_add(gap);
                vec![
                    TileRect::new(inner.x, inner.y, first, inner.height)?,
                    TileRect::new(second_x, inner.y, second, inner.height)?,
                    TileRect::new(third_x, inner.y, third, inner.height)?,
                ]
            }
            Self::ThreeAreas => {
                let available = inner.width.saturating_sub(gap);
                let primary = available.saturating_mul(2) / 3;
                let secondary = available.saturating_sub(primary);
                let right_x = inner.x.saturating_add(primary).saturating_add(gap);
                let available_height = inner.height.saturating_sub(gap);
                let top = available_height / 2;
                let bottom = available_height.saturating_sub(top);
                vec![
                    TileRect::new(inner.x, inner.y, primary, inner.height)?,
                    TileRect::new(right_x, inner.y, secondary, top)?,
                    TileRect::new(
                        right_x,
                        inner.y.saturating_add(top).saturating_add(gap),
                        secondary,
                        bottom,
                    )?,
                ]
            }
            Self::ThreeColumnsPrimary => {
                let available = inner.width.saturating_sub(gap.saturating_mul(2));
                let side = available / 4;
                let center = available.saturating_sub(side.saturating_mul(2));
                let center_x = inner.x.saturating_add(side).saturating_add(gap);
                let right_x = center_x.saturating_add(center).saturating_add(gap);
                vec![
                    TileRect::new(inner.x, inner.y, side, inner.height)?,
                    TileRect::new(center_x, inner.y, center, inner.height)?,
                    TileRect::new(right_x, inner.y, side, inner.height)?,
                ]
            }
            Self::FourAreas => {
                let available_width = inner.width.saturating_sub(gap);
                let left = available_width / 2;
                let right = available_width.saturating_sub(left);
                let available_height = inner.height.saturating_sub(gap);
                let top = available_height / 2;
                let bottom = available_height.saturating_sub(top);
                let right_x = inner.x.saturating_add(left).saturating_add(gap);
                let bottom_y = inner.y.saturating_add(top).saturating_add(gap);
                vec![
                    TileRect::new(inner.x, inner.y, left, top)?,
                    TileRect::new(right_x, inner.y, right, top)?,
                    TileRect::new(inner.x, bottom_y, left, bottom)?,
                    TileRect::new(right_x, bottom_y, right, bottom)?,
                ]
            }
        };

        zones
            .iter()
            .all(|zone| zone.width > 0 && zone.height > 0)
            .then_some(zones)
    }

    /// Returns the primary zone for the selected layout.
    ///
    /// The first zone is the initial placement; remaining zones are reserved
    /// for later explicit placement or Snap Assist.
    pub fn primary_zone(self, output: TileRect, gap: i32) -> Option<TileRect> {
        self.zones(output, gap)?.into_iter().next()
    }
}

#[cfg(test)]
mod tests {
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
}
