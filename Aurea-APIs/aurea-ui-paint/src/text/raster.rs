// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use swash::{
    scale::{Render, ScaleContext, Source, StrikeWith, image::Content},
    zeno::Format,
};

use crate::{Canvas, Color};

use super::glyph::Glyph;

/// Rasterizes one glyph, preferring native color outlines and bitmap strikes.
pub(super) fn rasterize(
    data: &[u8],
    index: u32,
    size: f32,
    scale: u32,
    scaler: &mut ScaleContext,
    glyph_id: u32,
) -> Option<Glyph> {
    let font = swash::FontRef::from_index(data, index as usize)?;
    let glyph_id = u16::try_from(glyph_id).ok()?;
    let mut scaler = scaler
        .builder(font)
        .size(size * scale as f32)
        .hint(false)
        .build();
    let mut render = Render::new(&[
        Source::ColorOutline(0),
        Source::ColorBitmap(StrikeWith::BestFit),
        Source::Outline,
    ]);
    render.format(Format::Alpha);
    let image = render.render(&mut scaler, glyph_id)?;
    let (width, height) = (image.placement.width, image.placement.height);
    if width == 0 || height == 0 || width > 4096 || height > 4096 {
        return None;
    }
    let colored = match image.content {
        Content::Mask => false,
        Content::Color => true,
        Content::SubpixelMask => return None,
    };
    Some(Glyph {
        width,
        height,
        left: image.placement.left,
        top: image.placement.top,
        pixels: image.data,
        colored,
    })
}

/// Paints one rasterized glyph at its shaped origin and baseline.
pub(super) fn paint(
    canvas: &mut Canvas,
    glyph: &Glyph,
    origin_x: i32,
    baseline_y: i32,
    color: Color,
) {
    let left = origin_x + glyph.left;
    let top = baseline_y - glyph.top;
    for row in 0..glyph.height as i32 {
        for column in 0..glyph.width as i32 {
            let (px, py) = (left + column, top + row);
            if px < 0 || py < 0 {
                continue;
            }
            let at = (row as usize * glyph.width as usize + column as usize)
                * if glyph.colored { 4 } else { 1 };
            if glyph.colored {
                let pixel = &glyph.pixels[at..at + 4];
                canvas.blend(
                    px as u32,
                    py as u32,
                    Color::rgba(pixel[0], pixel[1], pixel[2], pixel[3]),
                    255,
                );
            } else {
                canvas.blend(px as u32, py as u32, color, u32::from(glyph.pixels[at]));
            }
        }
    }
}
