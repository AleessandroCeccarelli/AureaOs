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
#[path = "../../tests/unit/tiling/snap_assist_tests.rs"]
mod tests;
