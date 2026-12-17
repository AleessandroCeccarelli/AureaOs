// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! SVG to premultiplied RGBA pixels, cached per icon and size.

use std::collections::HashMap;

use resvg::{tiny_skia, usvg};

use super::icon_source::ChromeIcon;

/// Rasterize a square SVG into `size` x `size` premultiplied RGBA bytes.
pub fn rasterize(svg: &str, size: u32) -> Option<Vec<u8>> {
    let tree =
        usvg::Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(size, size)?;
    let scale = size as f32 / tree.size().width();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Some(pixmap.take())
}

#[derive(Default)]
pub struct IconCache {
    rasters: HashMap<(ChromeIcon, u32), Option<Vec<u8>>>,
}

impl IconCache {
    pub fn get(&mut self, icon: ChromeIcon, size: u32) -> Option<&[u8]> {
        self.rasters
            .entry((icon, size))
            .or_insert_with(|| rasterize(icon.svg(), size))
            .as_deref()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/chrome_icon_raster_tests.rs"]
mod tests;
