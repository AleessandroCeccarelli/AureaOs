// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::RasterPage;

use crate::{PageLayout, Scroll};

/// Colours of one frame, as bytes in the order B, G, R, A (premultiplied).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colors {
    /// Behind and between the pages.
    pub background: [u8; 4],
    /// A page whose picture is not drawn yet.
    pub paper: [u8; 4],
}

/// Draws the pages that are in view into a `width` x `height` frame of
/// premultiplied BGRA bytes. `picture` gives the best picture available for a
/// page; one of another size than the page's place is stretched to fit, so
/// something sensible shows while the right picture is still being drawn.
pub fn compose<'a>(
    width: u32,
    height: u32,
    scroll: Scroll,
    layout: &PageLayout,
    colors: Colors,
    mut picture: impl FnMut(usize) -> Option<&'a RasterPage>,
) -> Vec<u8> {
    let mut frame = colors.background.repeat(width as usize * height as usize);
    let top = scroll.y;
    for page in layout.visible(top, top + height as f32) {
        let Some(rect) = layout.rect(page) else {
            continue;
        };
        let left = (rect.x - scroll.x).round() as i64;
        let upper = (rect.y - scroll.y).round() as i64;
        let (page_width, page_height) = (rect.width as i64, rect.height as i64);
        let source = picture(page);
        for row in upper.max(0)..(upper + page_height).min(height as i64) {
            let line = (row * width as i64) as usize * 4;
            for column in left.max(0)..(left + page_width).min(width as i64) {
                let target = line + column as usize * 4;
                let pixel = match source {
                    Some(raster) => {
                        sample(raster, column - left, row - upper, page_width, page_height)
                    }
                    None => colors.paper,
                };
                frame[target..target + 4].copy_from_slice(&pixel);
            }
        }
    }
    frame
}

/// The pixel of `raster` that lands on (`x`, `y`) of a `width` x `height` place.
fn sample(raster: &RasterPage, x: i64, y: i64, width: i64, height: i64) -> [u8; 4] {
    let source_x =
        (x * i64::from(raster.width()) / width.max(1)).min(i64::from(raster.width()) - 1);
    let source_y =
        (y * i64::from(raster.height()) / height.max(1)).min(i64::from(raster.height()) - 1);
    let at = ((source_y * i64::from(raster.width()) + source_x) * 4) as usize;
    let rgba = &raster.rgba()[at..at + 4];
    // Pages are opaque (drawn on white), so there is nothing to premultiply.
    [rgba[2], rgba[1], rgba[0], rgba[3]]
}
