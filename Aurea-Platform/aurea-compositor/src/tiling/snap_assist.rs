// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure geometry and offer construction for explicit Snap Assist choices.
//!
//! This module does not depend on Smithay or Wayland. The compositor supplies
//! already-filtered, visible toplevel candidates and applies the user's choice.

use super::{TileRect, snap_layout::SnapLayoutPreset};

/// Shared artwork and pointer-hit dimensions for Snap Assist candidate cards.
/// Title plates and thumbnails share one width so each suggestion reads as a
/// single compact card rather than two unrelated overlays.
pub const CANDIDATE_TITLE_MAX_WIDTH: i32 = CANDIDATE_THUMBNAIL_MAX_WIDTH;
pub const CANDIDATE_TITLE_HEIGHT: i32 = 36;
pub const CANDIDATE_THUMBNAIL_MAX_WIDTH: i32 = 160;
pub const CANDIDATE_THUMBNAIL_MAX_HEIGHT: i32 = 90;

/// Dimensions of one independent Snap Assist choice card, in logical pixels.
pub const CANDIDATE_CARD_WIDTH: i32 = CANDIDATE_THUMBNAIL_MAX_WIDTH + 16;
pub const CANDIDATE_CARD_HEIGHT: i32 = CANDIDATE_TITLE_HEIGHT + CANDIDATE_THUMBNAIL_MAX_HEIGHT + 16;
const CANDIDATE_CARD_GAP: i32 = 12;

/// Places candidate cards in a centered, bottom-aligned grid within the owning output.
/// The grid is independent from window geometry, so overlapping source windows
/// never cause their chooser cards to cover one another.
pub fn candidate_card_layout(output: TileRect, count: usize) -> Vec<TileRect> {
    if output.width <= 0 || output.height <= 0 || count == 0 {
        return Vec::new();
    }
    let stride = CANDIDATE_CARD_WIDTH.saturating_add(CANDIDATE_CARD_GAP);
    let columns = candidate_card_columns(output, count);
    let rows = count.div_ceil(columns);
    let total_width = (columns as i32)
        .saturating_mul(CANDIDATE_CARD_WIDTH)
        .saturating_add((columns.saturating_sub(1) as i32).saturating_mul(CANDIDATE_CARD_GAP));
    let total_height = (rows as i32)
        .saturating_mul(CANDIDATE_CARD_HEIGHT)
        .saturating_add((rows.saturating_sub(1) as i32).saturating_mul(CANDIDATE_CARD_GAP));
    let start_x = output
        .x
        .saturating_add(output.width.saturating_sub(total_width) / 2);
    let start_y = output.y.saturating_add(
        output
            .height
            .saturating_sub(total_height)
            .saturating_sub(24)
            .max(12),
    );
    (0..count)
        .map(|index| {
            let column = index % columns;
            let row = index / columns;
            TileRect {
                x: start_x.saturating_add((column as i32).saturating_mul(stride)),
                y: start_y.saturating_add(
                    (row as i32)
                        .saturating_mul(CANDIDATE_CARD_HEIGHT.saturating_add(CANDIDATE_CARD_GAP)),
                ),
                width: CANDIDATE_CARD_WIDTH,
                height: CANDIDATE_CARD_HEIGHT,
            }
        })
        .collect()
}

/// Number of columns used by the visible candidate-card grid.
pub fn candidate_card_columns(output: TileRect, count: usize) -> usize {
    if output.width <= 0 || count == 0 {
        return 0;
    }
    let stride = CANDIDATE_CARD_WIDTH.saturating_add(CANDIDATE_CARD_GAP);
    let available_width = output.width.saturating_sub(32).max(CANDIDATE_CARD_WIDTH);
    (((available_width.saturating_add(CANDIDATE_CARD_GAP) / stride).max(1)) as usize).min(count)
}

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
    /// The occupied list contains windows that must reserve their zones;
    /// normally this is the just-snapped window, while other visible windows
    /// remain eligible candidates that can be moved into the free zones.
    /// Candidates may include the snapped window; it is excluded by dragged_window_id.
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

/// Keyboard/pointer selection state for one immutable Snap Assist offer.
///
/// Indices are kept rather than references so the presentation layer can
/// rebuild labels or thumbnails without changing the selection contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapAssistSelection {
    zone_index: usize,
    window_index: usize,
}

impl SnapAssistSelection {
    /// Starts at the first available zone and first eligible window.
    pub fn first(offer: &SnapAssistOffer) -> Option<Self> {
        offer.is_actionable().then_some(Self {
            zone_index: 0,
            window_index: 0,
        })
    }

    /// Currently focused zone index.
    pub fn zone_index(self) -> usize {
        self.zone_index
    }

    /// Currently focused candidate index.
    pub fn window_index(self) -> usize {
        self.window_index
    }

    /// Moves focus through zones, wrapping at either end.
    pub fn move_zone(&mut self, delta: isize, offer: &SnapAssistOffer) -> bool {
        move_index(&mut self.zone_index, delta, offer.zones.len())
    }

    /// Moves focus through candidate windows, wrapping at either end.
    pub fn move_window(&mut self, delta: isize, offer: &SnapAssistOffer) -> bool {
        move_index(&mut self.window_index, delta, offer.windows.len())
    }

    /// Moves candidate focus vertically through the same columns shown on screen.
    /// A short final row clamps to its last real card instead of selecting a
    /// nonexistent grid cell or wrapping to an unrelated candidate.
    pub fn move_window_vertical(
        &mut self,
        delta: isize,
        columns: usize,
        offer: &SnapAssistOffer,
    ) -> bool {
        let length = offer.windows.len();
        if length == 0 || columns == 0 || delta == 0 {
            return false;
        }
        let current = self.window_index.min(length - 1);
        let row = current / columns;
        let column = current % columns;
        let rows = length.div_ceil(columns);
        let target_row = (row as isize + delta).clamp(0, rows.saturating_sub(1) as isize) as usize;
        let row_start = target_row.saturating_mul(columns);
        let row_end = row_start.saturating_add(columns).min(length);
        let target = row_start
            .saturating_add(column)
            .min(row_end.saturating_sub(1));
        let changed = target != self.window_index;
        self.window_index = target;
        changed
    }

    /// Selects a zone by index when it belongs to the current offer.
    pub fn select_zone(&mut self, index: usize, offer: &SnapAssistOffer) -> bool {
        if index >= offer.zones.len() {
            return false;
        }
        let changed = self.zone_index != index;
        self.zone_index = index;
        changed
    }

    /// Selects a candidate by index when it belongs to the current offer.
    pub fn select_window(&mut self, index: usize, offer: &SnapAssistOffer) -> bool {
        if index >= offer.windows.len() {
            return false;
        }
        let changed = self.window_index != index;
        self.window_index = index;
        changed
    }

    /// Restores the previous logical choice in a refreshed offer.
    ///
    /// Candidate indices can change when a window is unmapped or hidden.
    /// Preserve the selected candidate and zone by identity where possible;
    /// fall back to the first valid pair only when the old choice disappeared.
    pub fn reconcile(
        previous: Self,
        previous_offer: &SnapAssistOffer,
        next_offer: &SnapAssistOffer,
    ) -> Option<Self> {
        let (previous_window, previous_zone) = previous.placement(previous_offer)?;
        let mut next = Self::first(next_offer)?;

        if let Some(index) = next_offer
            .windows
            .iter()
            .position(|window| window == previous_window)
        {
            next.window_index = index;
        }
        if let Some(index) = next_offer
            .zones
            .iter()
            .position(|zone| *zone == previous_zone)
        {
            next.zone_index = index;
        }

        Some(next)
    }

    /// Resolves the focused pair into a concrete placement request.
    pub fn placement(self, offer: &SnapAssistOffer) -> Option<(&str, TileRect)> {
        Some((
            offer.windows.get(self.window_index)?.as_str(),
            *offer.zones.get(self.zone_index)?,
        ))
    }
}

fn move_index(index: &mut usize, delta: isize, length: usize) -> bool {
    if length == 0 {
        return false;
    }
    let next = (*index as isize + delta).rem_euclid(length as isize) as usize;
    let changed = next != *index;
    *index = next;
    changed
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
        .filter(|zone| {
            !occupied
                .iter()
                .any(|window| substantially_overlaps(*zone, *window))
        })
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
    let overlap_width = right.saturating_sub(left).max(0);
    let overlap_height = bottom.saturating_sub(top).max(0);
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
                    card.x.saturating_add(card.width)
                        <= output.x.saturating_add(output.width),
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

}
