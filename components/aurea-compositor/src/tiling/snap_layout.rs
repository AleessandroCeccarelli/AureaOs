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

/// A layout offered by the native Snap picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapLayoutPreset {
    TwoColumns,
    ThreeAreas,
    FourAreas,
}

impl SnapLayoutPreset {
    /// Returns the primary zone for the selected layout.
    ///
    /// The two-column and three-area layouts share a large leading zone.
    /// The four-area layout uses the upper-left quadrant. Remaining zones are
    /// intentionally left untouched for explicit placement or Snap Assist.
    pub fn primary_zone(self, output: TileRect, gap: i32) -> Option<TileRect> {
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
        match self {
            Self::TwoColumns => TileRect::new(
                inner.x,
                inner.y,
                inner.width.saturating_sub(gap) / 2,
                inner.height,
            ),
            // Three-area layouts reserve a wide primary column on the left
            // and two stacked secondary zones on the right.
            Self::ThreeAreas => TileRect::new(
                inner.x,
                inner.y,
                inner.width.saturating_sub(gap) * 2 / 3,
                inner.height,
            ),
            Self::FourAreas => TileRect::new(
                inner.x,
                inner.y,
                inner.width.saturating_sub(gap) / 2,
                inner.height.saturating_sub(gap) / 2,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output() -> TileRect {
        TileRect::new(100, 50, 1920, 1080).unwrap()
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
