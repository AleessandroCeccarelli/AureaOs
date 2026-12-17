// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal dropdown menus
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dropdown geometry and hit testing, independent from drawing.

use super::items::DropdownEntry;

pub const ITEM_HEIGHT: u32 = 34;
pub const SEPARATOR_HEIGHT: u32 = 9;
pub const PADDING: u32 = 6;
const MIN_WIDTH: u32 = 220;
const SIDE_PADDING: u32 = 14;
const COLUMN_GAP: u32 = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropdownLayout {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    /// (top y, height) of each entry, in entry order.
    pub rows: Vec<(u32, u32)>,
}

impl DropdownLayout {
    /// Place the entries below `(x, y)`; `measure` gives text width in pixels.
    pub fn compute(
        entries: &[DropdownEntry],
        (x, y): (u32, u32),
        measure: impl Fn(&str) -> f32,
    ) -> Self {
        let mut widest = 0.0f32;
        let mut top = y + PADDING;
        let mut rows = Vec::with_capacity(entries.len());
        for entry in entries {
            match entry {
                DropdownEntry::Item {
                    label, shortcut, ..
                } => {
                    let hint = shortcut.as_deref().map_or(0.0, &measure);
                    widest = widest.max(measure(label) + hint);
                    rows.push((top, ITEM_HEIGHT));
                    top += ITEM_HEIGHT;
                }
                DropdownEntry::Separator => {
                    rows.push((top, SEPARATOR_HEIGHT));
                    top += SEPARATOR_HEIGHT;
                }
            }
        }
        Self {
            x,
            y,
            width: (widest as u32 + 2 * SIDE_PADDING + COLUMN_GAP + 16).max(MIN_WIDTH),
            height: top + PADDING - y,
            rows,
        }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x as f32
            && x < (self.x + self.width) as f32
            && y >= self.y as f32
            && y < (self.y + self.height) as f32
    }

    /// Index of the clickable item under the point; separators never match.
    pub fn item_at(&self, entries: &[DropdownEntry], x: f32, y: f32) -> Option<usize> {
        if !self.contains(x, y) {
            return None;
        }
        self.rows
            .iter()
            .zip(entries)
            .position(|(&(top, height), entry)| {
                matches!(entry, DropdownEntry::Item { .. })
                    && y >= top as f32
                    && y < (top + height) as f32
            })
    }
}

#[cfg(test)]
#[path = "../../tests/unit/dropdown_layout_tests.rs"]
mod tests;
