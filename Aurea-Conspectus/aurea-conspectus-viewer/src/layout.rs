// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::ops::Range;

use aurea_conspectus_core::{PageSize, Rotation};

/// A rectangle in device pixels, in the coordinates of the whole stack of pages.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }
}

/// All pages one under the other, centred, each at the same scale.
#[derive(Debug, Clone, PartialEq)]
pub struct PageLayout {
    rects: Vec<Rect>,
    content_width: f32,
    content_height: f32,
}

impl PageLayout {
    /// `scale` maps page pixels to device pixels; `viewport_width` centres
    /// narrower pages; `gap` separates pages and `margin` surrounds them.
    pub fn new(
        sizes: &[PageSize],
        rotation: Rotation,
        scale: f32,
        viewport_width: f32,
        gap: f32,
        margin: f32,
    ) -> Self {
        let shown: Vec<(f32, f32)> = sizes
            .iter()
            .map(|size| {
                let (width, height) = if rotation.swaps_axes() {
                    (size.height, size.width)
                } else {
                    (size.width, size.height)
                };
                ((width * scale).max(1.0), (height * scale).max(1.0))
            })
            .collect();
        let widest = shown.iter().map(|(width, _)| *width).fold(0.0, f32::max);
        let content_width = (widest + 2.0 * margin).max(viewport_width);
        let mut y = margin;
        let rects = shown
            .iter()
            .map(|&(width, height)| {
                let rect = Rect {
                    x: ((content_width - width) / 2.0).floor(),
                    y: y.floor(),
                    width: width.round(),
                    height: height.round(),
                };
                y += height + gap;
                rect
            })
            .collect();
        let content_height = (y - gap + margin).max(margin * 2.0);
        Self {
            rects,
            content_width,
            content_height,
        }
    }

    pub fn page_count(&self) -> usize {
        self.rects.len()
    }

    pub fn rect(&self, page: usize) -> Option<Rect> {
        self.rects.get(page).copied()
    }

    pub fn content_size(&self) -> (f32, f32) {
        (self.content_width, self.content_height)
    }

    /// The page under row `y`, or the nearest one when `y` is in a gap.
    pub fn page_at(&self, y: f32) -> usize {
        let after = self.rects.partition_point(|rect| rect.bottom() <= y);
        let Some(next) = self.rects.get(after) else {
            return self.rects.len().saturating_sub(1);
        };
        if after == 0 || y >= next.y {
            return after;
        }
        let previous = &self.rects[after - 1];
        if y - previous.bottom() < next.y - y {
            after - 1
        } else {
            after
        }
    }

    /// The pages that touch rows `top..bottom`.
    pub fn visible(&self, top: f32, bottom: f32) -> Range<usize> {
        let first = self.rects.partition_point(|rect| rect.bottom() <= top);
        let last = self.rects.partition_point(|rect| rect.y < bottom);
        first..last.max(first)
    }
}
