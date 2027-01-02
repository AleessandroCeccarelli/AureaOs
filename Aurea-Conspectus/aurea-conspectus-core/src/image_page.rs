// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::{ImageDocument, PageSize, PageSource, RasterPage, RenderError, render_dimensions};

/// An image is a document of one page whose size is its pixel size. It is
/// drawn on white at the asked scale: shrinking averages the pixels it
/// covers, enlarging interpolates between neighbours, and transparent parts
/// show the white paper.
impl PageSource for ImageDocument {
    fn page_count(&self) -> usize {
        1
    }

    fn page_size(&self, page: usize) -> Option<PageSize> {
        (page == 0).then(|| ImageDocument::page_size(self))
    }

    fn render(&self, page: usize, scale: f32) -> Result<RasterPage, RenderError> {
        if page != 0 {
            return Err(RenderError::NoSuchPage);
        }
        let image = self.image();
        let (source_w, source_h) = (image.width() as usize, image.height() as usize);
        let (width, height) = render_dimensions(ImageDocument::page_size(self), scale)
            .ok_or(RenderError::TooLarge)?;
        let rgba = resample(
            image.pixels(),
            source_w,
            source_h,
            width as usize,
            height as usize,
        );
        RasterPage::new(width, height, rgba).ok_or(RenderError::Backend)
    }
}

/// The colour of one source pixel over white, as floats 0..=255.
fn over_white(pixels: &[u8], at: usize) -> [f32; 3] {
    let alpha = f32::from(pixels[at * 4 + 3]) / 255.0;
    let mix = |channel: u8| f32::from(channel) * alpha + 255.0 * (1.0 - alpha);
    [
        mix(pixels[at * 4]),
        mix(pixels[at * 4 + 1]),
        mix(pixels[at * 4 + 2]),
    ]
}

fn resample(pixels: &[u8], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(dw * dh * 4);
    let (x_ratio, y_ratio) = (sw as f32 / dw as f32, sh as f32 / dh as f32);
    for y in 0..dh {
        for x in 0..dw {
            let colour = if x_ratio > 1.0 || y_ratio > 1.0 {
                average(pixels, sw, sh, x, y, x_ratio, y_ratio)
            } else {
                interpolate(pixels, sw, sh, x, y, x_ratio, y_ratio)
            };
            out.extend_from_slice(&[
                colour[0].round() as u8,
                colour[1].round() as u8,
                colour[2].round() as u8,
                255,
            ]);
        }
    }
    out
}

/// The mean of the source pixels under destination pixel (`x`, `y`).
fn average(pixels: &[u8], sw: usize, sh: usize, x: usize, y: usize, xr: f32, yr: f32) -> [f32; 3] {
    let x0 = ((x as f32 * xr) as usize).min(sw - 1);
    let y0 = ((y as f32 * yr) as usize).min(sh - 1);
    let x1 = (((x + 1) as f32 * xr).ceil() as usize).clamp(x0 + 1, sw);
    let y1 = (((y + 1) as f32 * yr).ceil() as usize).clamp(y0 + 1, sh);
    let mut sum = [0.0_f32; 3];
    for sy in y0..y1 {
        for sx in x0..x1 {
            let c = over_white(pixels, sy * sw + sx);
            sum[0] += c[0];
            sum[1] += c[1];
            sum[2] += c[2];
        }
    }
    let count = ((x1 - x0) * (y1 - y0)) as f32;
    [sum[0] / count, sum[1] / count, sum[2] / count]
}

/// Bilinear sample at the centre of destination pixel (`x`, `y`).
fn interpolate(
    pixels: &[u8],
    sw: usize,
    sh: usize,
    x: usize,
    y: usize,
    xr: f32,
    yr: f32,
) -> [f32; 3] {
    let fx = ((x as f32 + 0.5) * xr - 0.5).clamp(0.0, (sw - 1) as f32);
    let fy = ((y as f32 + 0.5) * yr - 0.5).clamp(0.0, (sh - 1) as f32);
    let (x0, y0) = (fx as usize, fy as usize);
    let (x1, y1) = ((x0 + 1).min(sw - 1), (y0 + 1).min(sh - 1));
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    let at = |sx: usize, sy: usize| over_white(pixels, sy * sw + sx);
    let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
    let mut out = [0.0_f32; 3];
    for i in 0..3 {
        let top = a[i] + (b[i] - a[i]) * tx;
        let bottom = c[i] + (d[i] - c[i]) * tx;
        out[i] = top + (bottom - top) * ty;
    }
    out
}
