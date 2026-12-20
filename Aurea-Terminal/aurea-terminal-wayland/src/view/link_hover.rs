// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Underlines the URL under the pointer while Ctrl is held.

use super::TerminalView;
use super::geometry::{CONTENT_PAD_X, CONTENT_PAD_Y};
use crate::Color;
use crate::chrome::Canvas;
use crate::input::GridPoint;
use crate::links::{LinkSpan, link_at};

impl TerminalView {
    /// The link under the pointer and its visible row, when Ctrl is held.
    pub(super) fn hovered_link(&self) -> Option<(usize, LinkSpan)> {
        if !self.modifiers.control
            || self.dropdown.is_some()
            || !matches!(self.overlay, crate::overlay::Overlay::None)
        {
            return None;
        }
        let (x, y) = self.pointer;
        if y < f64::from(self.painter.strip_height()) {
            return None;
        }
        let cell: GridPoint = self.visible_cell(x, y);
        let snapshot = self.app.active_render_snapshot()?;
        let row = snapshot.row(self.first_visible_row() + cell.row)?;
        link_at(row.cells(), cell.column).map(|span| (cell.row, span))
    }

    /// Whether the pointer is over a link that Ctrl+click would open, so the
    /// host can show the hand cursor.
    pub fn pointer_over_link(&self) -> bool {
        self.hovered_link().is_some()
    }

    pub(super) fn paint_link_underline(&self, bytes: &mut [u8], color: Color) {
        let Some((row, span)) = self.hovered_link() else {
            return;
        };
        let metrics = self.painter.metrics();
        let k = self.scale;
        let mut canvas = Canvas::new(bytes, self.width * k, k);
        let cell_w = u32::from(metrics.cell_width);
        let cell_h = u32::from(metrics.cell_height);
        let x = CONTENT_PAD_X * k + span.start as u32 * cell_w;
        let bottom = (self.painter.strip_height() + CONTENT_PAD_Y) * k + (row as u32 + 1) * cell_h;
        let thickness = k.max(1);
        canvas.fill_px(
            x,
            bottom.saturating_sub(thickness + k),
            (span.end - span.start) as u32 * cell_w,
            thickness,
            color,
        );
    }

    /// Redraw when Ctrl toggles or the pointer moves over a possible link.
    pub(super) fn refresh_link_hover(&mut self) {
        if self.modifiers.control {
            self.dirty = true;
        }
    }
}
