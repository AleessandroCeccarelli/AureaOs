// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure geometry and hit testing for the Launcher clipboard-history flyout.
//!
//! The toggle sits at the top-right corner of the Launcher panel and the
//! flyout opens on its right, vertically aligned with the panel, so artwork
//! and pointer input derive from the same rectangles.

use crate::desktop::DockPresentationRect;

const TOGGLE_SIZE: f32 = 36.0;
const TOGGLE_MARGIN: f32 = 12.0;
const FLYOUT_WIDTH: f32 = 340.0;
const FLYOUT_GAP: f32 = 8.0;
const HEADER_HEIGHT: f32 = 48.0;
const CLEAR_SIZE: f32 = 32.0;
const HEADER_PADDING: f32 = 12.0;
const ROW_HEIGHT: f32 = 52.0;
const ROW_PADDING: f32 = 6.0;
const MIN_FLYOUT_HEIGHT: f32 = 160.0;

/// What a pointer position hit inside the flyout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardFlyoutHit {
    Clear,
    Enable,
    Row(usize),
    Background,
}

/// Fluent toggle button rectangle inside the Launcher panel.
pub fn toggle_rect(launcher_panel: DockPresentationRect) -> DockPresentationRect {
    DockPresentationRect {
        x: launcher_panel.x + launcher_panel.width - TOGGLE_MARGIN - TOGGLE_SIZE,
        y: launcher_panel.y + TOGGLE_MARGIN,
        width: TOGGLE_SIZE,
        height: TOGGLE_SIZE,
    }
}

/// Flyout rectangle to the right of the Launcher, or to its left when the
/// output has no room on the right.
pub fn flyout_rect(
    launcher_panel: DockPresentationRect,
    output_size: (f32, f32),
) -> Option<DockPresentationRect> {
    if !launcher_panel.is_valid() || !output_size.0.is_finite() || !output_size.1.is_finite() {
        return None;
    }
    let height = launcher_panel
        .height
        .max(MIN_FLYOUT_HEIGHT)
        .min(output_size.1);
    let y = launcher_panel.y.min((output_size.1 - height).max(0.0));
    let right_x = launcher_panel.x + launcher_panel.width + FLYOUT_GAP;
    let x = if right_x + FLYOUT_WIDTH <= output_size.0 {
        right_x
    } else {
        launcher_panel.x - FLYOUT_GAP - FLYOUT_WIDTH
    };
    let rect = DockPresentationRect {
        x,
        y,
        width: FLYOUT_WIDTH,
        height,
    };
    rect.is_valid().then_some(rect)
}

/// Clipboard-history row on the Privacy settings page, in the 960x600
/// coordinate space of the System Settings artwork.
pub fn settings_row_rect() -> DockPresentationRect {
    DockPresentationRect {
        x: 324.0,
        y: 104.0,
        width: 592.0,
        height: 72.0,
    }
}

/// "Clear history" button inside the flyout header.
pub fn clear_rect(flyout: DockPresentationRect) -> DockPresentationRect {
    DockPresentationRect {
        x: flyout.x + flyout.width - HEADER_PADDING - CLEAR_SIZE,
        y: flyout.y + (HEADER_HEIGHT - CLEAR_SIZE) / 2.0,
        width: CLEAR_SIZE,
        height: CLEAR_SIZE,
    }
}

/// How many rows fit under the header.
pub fn visible_row_capacity(flyout: DockPresentationRect) -> usize {
    ((flyout.height - HEADER_HEIGHT - ROW_PADDING) / ROW_HEIGHT)
        .floor()
        .max(0.0) as usize
}

/// Rectangle of one visible row.
pub fn row_rect(flyout: DockPresentationRect, index: usize) -> Option<DockPresentationRect> {
    if index >= visible_row_capacity(flyout) {
        return None;
    }
    Some(DockPresentationRect {
        x: flyout.x + ROW_PADDING,
        y: flyout.y + HEADER_HEIGHT + index as f32 * ROW_HEIGHT,
        width: flyout.width - 2.0 * ROW_PADDING,
        height: ROW_HEIGHT,
    })
}

/// Hit-tests a point against the flyout. `None` means outside the flyout.
/// While history is disabled the body is one "enable" call to action.
pub fn hit_test(
    flyout: DockPresentationRect,
    point: (f32, f32),
    enabled: bool,
    entry_count: usize,
) -> Option<ClipboardFlyoutHit> {
    if !flyout.contains(point) {
        return None;
    }
    if !enabled {
        return Some(if point.1 >= flyout.y + HEADER_HEIGHT {
            ClipboardFlyoutHit::Enable
        } else {
            ClipboardFlyoutHit::Background
        });
    }
    if clear_rect(flyout).contains(point) {
        return Some(ClipboardFlyoutHit::Clear);
    }
    let visible = visible_row_capacity(flyout).min(entry_count);
    for index in 0..visible {
        if row_rect(flyout, index).is_some_and(|row| row.contains(point)) {
            return Some(ClipboardFlyoutHit::Row(index));
        }
    }
    Some(ClipboardFlyoutHit::Background)
}
