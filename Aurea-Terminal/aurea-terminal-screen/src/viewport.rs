// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-independent viewport navigation over retained terminal rows.

use std::ops::Range;

use crate::SearchMatch;

/// Viewport position over the combined scrollback and visible screen.
///
/// The offset is measured in rows from the live bottom: zero means that new
/// output remains visible. A positive offset keeps the user reading history
/// while output continues to arrive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TerminalViewport {
    rows_from_bottom: usize,
}

impl TerminalViewport {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn rows_from_bottom(&self) -> usize {
        self.rows_from_bottom
    }

    pub fn is_following_output(&self) -> bool {
        self.rows_from_bottom == 0
    }

    /// Scroll toward older output. The offset is clamped to available history.
    pub fn scroll_up(&mut self, count: usize, total_rows: usize, viewport_rows: usize) {
        let maximum = total_rows.saturating_sub(viewport_rows);
        self.rows_from_bottom = self.rows_from_bottom.saturating_add(count).min(maximum);
    }

    /// Scroll toward newer output. Reaching zero resumes follow-output mode.
    pub fn scroll_down(&mut self, count: usize) {
        self.rows_from_bottom = self.rows_from_bottom.saturating_sub(count);
    }

    pub fn scroll_to_bottom(&mut self) {
        self.rows_from_bottom = 0;
    }

    /// Place the requested absolute row at the bottom of the viewport.
    ///
    /// Rows use the same oldest-first coordinate space as SearchPoint:
    /// scrollback first, then visible screen rows.
    pub fn scroll_to_row(&mut self, row: usize, total_rows: usize, viewport_rows: usize) {
        if total_rows == 0 || viewport_rows == 0 {
            self.rows_from_bottom = 0;
            return;
        }
        let target = row.min(total_rows - 1);
        let top = target.saturating_add(1).saturating_sub(viewport_rows);
        self.rows_from_bottom = total_rows.saturating_sub(top + viewport_rows);
    }

    /// Return the visible row range in oldest-first combined history coordinates.
    pub fn visible_range(&self, total_rows: usize, viewport_rows: usize) -> Range<usize> {
        if viewport_rows == 0 || total_rows == 0 {
            return 0..0;
        }
        let height = viewport_rows.min(total_rows);
        let maximum = total_rows.saturating_sub(height);
        let offset = self.rows_from_bottom.min(maximum);
        let start = maximum - offset;
        start..start + height
    }

    /// Reveal a search match using oldest-first combined history coordinates.
    /// The matched row is placed near the viewport bottom to preserve preceding context.
    pub fn reveal_match(&mut self, found: &SearchMatch, total_rows: usize, viewport_rows: usize) {
        self.scroll_to_row(found.start.row, total_rows, viewport_rows);
    }

    /// Re-clamp after scrollback eviction, resize, or a clear operation.
    pub fn clamp(&mut self, total_rows: usize, viewport_rows: usize) {
        self.rows_from_bottom = self
            .rows_from_bottom
            .min(total_rows.saturating_sub(viewport_rows));
    }
}

#[cfg(test)]
#[path = "../tests/unit/viewport_tests.rs"]
mod tests;
