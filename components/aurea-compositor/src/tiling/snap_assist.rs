// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure geometry and offer construction for explicit Snap Assist choices.
//!
//! This module does not depend on Smithay or Wayland. The compositor supplies
//! already-filtered, visible toplevel candidates and applies the user's choice.

use super::{TileRect, snap_layout::SnapLayoutPreset};

/// A visible window that can be offered for an unused Snap zone.
///
/// The caller owns eligibility (mapped, non-minimized, active workspace and
/// same output); this value carries only stable identity and logical bounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapAssistWindow {
    pub id: String,
    pub bounds: TileRect,
}

/// Explicit choices prepared after the primary Snap placement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapAssistOffer {
    /// Unoccupied zones in visual order.
    pub zones: Vec<TileRect>,
    /// Eligible windows intersecting the selected output, excluding the
    /// window that initiated the Snap operation.
    pub windows: Vec<String>,
}

impl SnapAssistOffer {
    /// Builds an offer from compositor-filtered visible windows.
    ///
    /// The occupied list should include the just-snapped window and every
    /// other visible window on this output. Candidates may include the
    /// snapped window; it is excluded by dragged_window_id.
    pub fn new(
        preset: SnapLayoutPreset,
        output: TileRect,
        gap: i32,
        occupied: &[TileRect],
        candidates: &[SnapAssistWindow],
        dragged_window_id: &str,
    ) -> Self {
        let zones = unused_zones(preset, output, gap, occupied);
        let windows = candidates
            .iter()
            .filter(|candidate| candidate.id != dragged_window_id)
            .filter(|candidate| intersects(output, candidate.bounds))
            .map(|candidate| candidate.id.clone())
            .collect();

        Self { zones, windows }
    }

    /// Whether there is at least one meaningful follow-up choice.
    pub fn is_actionable(&self) -> bool {
        !self.zones.is_empty() && !self.windows.is_empty()
    }
}

/// Returns preset zones that are not already substantially occupied.
///
/// A zone is considered occupied when an existing window covers at least
/// half of its area. This tolerates small placement gaps and edge rounding
/// while avoiding suggestions that would overlap most of another window.
pub fn unused_zones(
    preset: SnapLayoutPreset,
    output: TileRect,
    gap: i32,
    occupied: &[TileRect],
) -> Vec<TileRect> {
    preset
        .zones(output, gap)
        .unwrap_or_default()
        .into_iter()
        .filter(|zone| !occupied.iter().any(|window| substantially_overlaps(*zone, *window)))
        .collect()
}

fn intersects(first: TileRect, second: TileRect) -> bool {
    if first.width <= 0 || first.height <= 0 || second.width <= 0 || second.height <= 0 {
        return false;
    }

    first.x < second.x.saturating_add(second.width)
        && second.x < first.x.saturating_add(first.width)
        && first.y < second.y.saturating_add(second.height)
        && second.y < first.y.saturating_add(first.height)
}

fn substantially_overlaps(zone: TileRect, window: TileRect) -> bool {
    if zone.width <= 0 || zone.height <= 0 || window.width <= 0 || window.height <= 0 {
        return false;
    }

    let left = zone.x.max(window.x);
    let top = zone.y.max(window.y);
    let right = zone
        .x
        .saturating_add(zone.width)
        .min(window.x.saturating_add(window.width));
    let bottom = zone
        .y
        .saturating_add(zone.height)
        .min(window.y.saturating_add(window.height));
    let overlap_width = right.saturating_sub(left);
    let overlap_height = bottom.saturating_sub(top);
    let overlap_area = i64::from(overlap_width).saturating_mul(i64::from(overlap_height));
    let zone_area = i64::from(zone.width).saturating_mul(i64::from(zone.height));

    zone_area > 0 && overlap_area.saturating_mul(2) >= zone_area
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output() -> TileRect {
        TileRect::new(0, 0, 1920, 1080).unwrap()
    }

    #[test]
    fn keeps_only_the_unoccupied_two_column_zone() {
        let zones = SnapLayoutPreset::TwoColumns.zones(output(), 8).unwrap();
        let available = unused_zones(
            SnapLayoutPreset::TwoColumns,
            output(),
            8,
            &[zones[0]],
        );
        assert_eq!(available, vec![zones[1]]);
    }

    #[test]
    fn keeps_both_secondary_zones_after_three_area_primary_placement() {
        let zones = SnapLayoutPreset::ThreeAreas.zones(output(), 8).unwrap();
        let available = unused_zones(
            SnapLayoutPreset::ThreeAreas,
            output(),
            8,
            &[zones[0]],
        );
        assert_eq!(available, zones[1..]);
    }

    #[test]
    fn identifies_all_free_quadrants_when_no_window_is_present() {
        let available = unused_zones(
            SnapLayoutPreset::FourAreas,
            output(),
            8,
            &[],
        );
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
        let candidates = vec![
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
}
