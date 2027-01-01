// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::PageLayout;

/// The top-left corner of the window over the stack of pages.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Scroll {
    pub x: f32,
    pub y: f32,
}

impl Scroll {
    /// Keeps the window inside the content.
    pub fn clamped(self, content: (f32, f32), viewport: (f32, f32)) -> Self {
        Self {
            x: self.x.clamp(0.0, (content.0 - viewport.0).max(0.0)),
            y: self.y.clamp(0.0, (content.1 - viewport.1).max(0.0)),
        }
    }

    pub fn by(self, dx: f32, dy: f32, content: (f32, f32), viewport: (f32, f32)) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
        }
        .clamped(content, viewport)
    }

    /// Puts the top of `page` at the top of the window, keeping the sideways position.
    pub fn to_page(
        self,
        layout: &PageLayout,
        page: usize,
        margin: f32,
        viewport: (f32, f32),
    ) -> Self {
        let y = layout
            .rect(page)
            .map_or(0.0, |rect| rect.y - margin.min(rect.y));
        Self { x: self.x, y }.clamped(layout.content_size(), viewport)
    }

    /// After a zoom, keeps what was at row `focus_y` of the window (a point
    /// of a page) at the same row, so the page does not jump.
    pub fn after_zoom(
        self,
        old: &PageLayout,
        new: &PageLayout,
        focus_y: f32,
        viewport: (f32, f32),
    ) -> Self {
        let y = self.y + focus_y;
        let page = old.page_at(y);
        let (Some(from), Some(to)) = (old.rect(page), new.rect(page)) else {
            return self.clamped(new.content_size(), viewport);
        };
        let fraction = if from.height > 0.0 {
            ((y - from.y) / from.height).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let target = to.y + fraction * to.height;
        let ratio = if old.content_size().0 > 0.0 {
            new.content_size().0 / old.content_size().0
        } else {
            1.0
        };
        Self {
            x: self.x * ratio,
            y: target - focus_y,
        }
        .clamped(new.content_size(), viewport)
    }
}
