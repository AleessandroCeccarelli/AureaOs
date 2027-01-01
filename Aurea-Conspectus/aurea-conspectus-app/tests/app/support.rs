// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{thread::sleep, time::Duration};

use aurea_conspectus_core::{PageSize, PageSource, RasterPage, RenderError, render_dimensions};

/// A document of made-up pages: page `n` is painted with red value `n * 20`.
pub struct FakeSource {
    pub sizes: Vec<PageSize>,
    pub delay: Duration,
    /// Pages that cannot be drawn.
    pub broken: Vec<usize>,
}

impl FakeSource {
    pub fn new(count: usize, width: f32, height: f32) -> Self {
        Self {
            sizes: vec![PageSize { width, height }; count],
            delay: Duration::ZERO,
            broken: Vec::new(),
        }
    }
}

impl PageSource for FakeSource {
    fn page_count(&self) -> usize {
        self.sizes.len()
    }

    fn page_size(&self, page: usize) -> Option<PageSize> {
        self.sizes.get(page).copied()
    }

    fn render(&self, page: usize, scale: f32) -> Result<RasterPage, RenderError> {
        sleep(self.delay);
        if self.broken.contains(&page) {
            return Err(RenderError::Backend);
        }
        let size = self.sizes.get(page).copied().ok_or(RenderError::Backend)?;
        let (width, height) = render_dimensions(size, scale).ok_or(RenderError::Backend)?;
        let pixel = [(page as u8).wrapping_mul(20), 0, 0, 255];
        let rgba = pixel.repeat((width * height) as usize);
        RasterPage::new(width, height, rgba).ok_or(RenderError::Backend)
    }
}

/// The red value of page `n`, as it lands in a BGRA frame (third byte).
pub fn red_of(page: usize) -> u8 {
    (page as u8).wrapping_mul(20)
}

/// The pixel at (`x`, `y`) of a BGRA frame `width` pixels wide.
pub fn pixel(frame: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * width + x) * 4) as usize;
    frame[at..at + 4].try_into().unwrap()
}
