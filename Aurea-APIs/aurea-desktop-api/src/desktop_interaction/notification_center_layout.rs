// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Geometry and hit testing of the notification center, in logical output
//! pixels. Drawing and pointer input both use these functions.

use crate::desktop::DockPresentationRect;

pub const PANEL_WIDTH: f32 = 380.0;
pub const EDGE_MARGIN: f32 = 12.0;
pub const HEADER_HEIGHT: f32 = 56.0;
pub const ROW_HEIGHT: f32 = 92.0;
pub const ROW_GAP: f32 = 8.0;
pub const CLOSE_SIZE: f32 = 24.0;
pub const CLOSE_INSET: f32 = 10.0;
const CLEAR_WIDTH: f32 = 118.0;
const CLEAR_HEIGHT: f32 = 28.0;

/// The panel: full height on the right edge, inside the margins.
pub fn panel_rect(output_size: (f32, f32)) -> Option<DockPresentationRect> {
    let height = output_size.1 - 2.0 * EDGE_MARGIN;
    let width = PANEL_WIDTH.min(output_size.0 - 2.0 * EDGE_MARGIN);
    if !(output_size.0.is_finite() && output_size.1.is_finite()) || width < 160.0 || height < 160.0
    {
        return None;
    }
    Some(DockPresentationRect {
        x: output_size.0 - EDGE_MARGIN - width,
        y: EDGE_MARGIN,
        width,
        height,
    })
}

/// "Clear all" button in the header.
pub fn clear_all_rect(panel: DockPresentationRect) -> DockPresentationRect {
    DockPresentationRect {
        x: panel.x + panel.width - 16.0 - CLEAR_WIDTH,
        y: panel.y + (HEADER_HEIGHT - CLEAR_HEIGHT) / 2.0,
        width: CLEAR_WIDTH,
        height: CLEAR_HEIGHT,
    }
}

/// How many rows fit under the header.
pub fn visible_rows(panel: DockPresentationRect) -> usize {
    let room = panel.height - HEADER_HEIGHT - EDGE_MARGIN;
    ((room + ROW_GAP) / (ROW_HEIGHT + ROW_GAP)).floor().max(0.0) as usize
}

/// The first entry shown, kept so the window never ends past the last
/// entry: with `count` entries and room for `visible`, at most
/// `count - visible` entries can be scrolled out of the top.
pub fn clamp_first_visible(first: usize, count: usize, visible: usize) -> usize {
    first.min(count.saturating_sub(visible))
}

/// The scroll indicator in the right margin of the panel; `None` when every
/// entry fits and there is nothing to scroll.
pub fn scroll_thumb(
    panel: DockPresentationRect,
    count: usize,
    first_visible: usize,
) -> Option<DockPresentationRect> {
    let visible = visible_rows(panel);
    if visible == 0 || count <= visible {
        return None;
    }
    let track = visible as f32 * (ROW_HEIGHT + ROW_GAP) - ROW_GAP;
    let height = (track * visible as f32 / count as f32).clamp(24.0, track);
    let last_first = count - visible;
    let first = clamp_first_visible(first_visible, count, visible);
    let travel = track - height;
    Some(DockPresentationRect {
        x: panel.x + panel.width - 7.0,
        y: panel.y + HEADER_HEIGHT + travel * first as f32 / last_first as f32,
        width: 3.0,
        height,
    })
}

pub fn row_rect(panel: DockPresentationRect, index: usize) -> DockPresentationRect {
    DockPresentationRect {
        x: panel.x + 12.0,
        y: panel.y + HEADER_HEIGHT + index as f32 * (ROW_HEIGHT + ROW_GAP),
        width: panel.width - 24.0,
        height: ROW_HEIGHT,
    }
}

pub fn close_rect(row: DockPresentationRect) -> DockPresentationRect {
    DockPresentationRect {
        x: row.x + row.width - CLOSE_INSET - CLOSE_SIZE,
        y: row.y + CLOSE_INSET,
        width: CLOSE_SIZE,
        height: CLOSE_SIZE,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CenterHit {
    Close(usize),
    ClearAll,
    /// Inside the panel but on no control.
    Panel,
}

/// `None` means outside the panel, which closes the center. `Close` carries
/// the index in the full entry list, not the position on screen.
pub fn hit_test(
    panel: DockPresentationRect,
    point: (f32, f32),
    entry_count: usize,
    first_visible: usize,
) -> Option<CenterHit> {
    if !panel.contains(point) {
        return None;
    }
    if entry_count > 0 && clear_all_rect(panel).contains(point) {
        return Some(CenterHit::ClearAll);
    }
    let visible = visible_rows(panel);
    let first = clamp_first_visible(first_visible, entry_count, visible);
    let rows = (entry_count - first).min(visible);
    for position in 0..rows {
        if close_rect(row_rect(panel, position)).contains(point) {
            return Some(CenterHit::Close(first + position));
        }
    }
    Some(CenterHit::Panel)
}
