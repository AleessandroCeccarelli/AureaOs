// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

//! Software compositing of premultiplied RGBA snapshots onto an opaque frame.
//!
//! Mirrors what the GPU presenter does for shell panels: a snapshot is sampled
//! bilinearly into its logical rectangle and blended source-over, premultiplied.

use std::{fs::File, io::BufWriter, path::Path, process::Command};

use aurea_desktop_api::desktop::DockPresentationRect;
use aurea_human_interfaces::{SymbolName, SymbolVariant};

use crate::{DesktopTheme, buffer::ShmBufferSnapshot};

/// An opaque RGB frame in 0..255 floating point.
pub struct Frame {
    width: usize,
    height: usize,
    rgb: Vec<f32>,
}

impl Frame {
    /// A blue "ribbon" wallpaper in the spirit of the AureaOS default, so
    /// translucent panels are judged against a realistic, busy background.
    pub fn wallpaper(width: usize, height: usize, theme: DesktopTheme) -> Self {
        let mut rgb = Vec::with_capacity(width * height * 3);
        for y in 0..height {
            for x in 0..width {
                let u = x as f32 / width as f32;
                let v = y as f32 / height as f32;
                let ribbon =
                    (-((v - (0.78 - 0.45 * u + 0.08 * (u * 9.0).sin())) * 9.0).powi(2)).exp();
                let base = [
                    8.0 + 20.0 * v,
                    30.0 + 70.0 * (1.0 - v) * u,
                    110.0 + 110.0 * u * (1.0 - v),
                ];
                let dim = if theme == DesktopTheme::Dark {
                    0.45
                } else {
                    1.0
                };
                for (channel, value) in base.iter().enumerate() {
                    let lift = ribbon * [90.0, 150.0, 120.0][channel];
                    rgb.push(((value + lift) * dim).clamp(0.0, 255.0));
                }
            }
        }
        Self { width, height, rgb }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// Blends `snapshot` into `rect` (logical pixels == frame pixels) at `opacity`.
    pub(crate) fn blend(
        &mut self,
        snapshot: &ShmBufferSnapshot,
        rect: DockPresentationRect,
        opacity: f32,
    ) {
        let (sw, sh) = (snapshot.width() as f32, snapshot.height() as f32);
        let x0 = rect.x.floor().max(0.0) as usize;
        let y0 = rect.y.floor().max(0.0) as usize;
        let x1 = ((rect.x + rect.width).ceil() as usize).min(self.width);
        let y1 = ((rect.y + rect.height).ceil() as usize).min(self.height);
        for y in y0..y1 {
            for x in x0..x1 {
                let sx = ((x as f32 + 0.5 - rect.x) / rect.width * sw - 0.5).clamp(0.0, sw - 1.0);
                let sy = ((y as f32 + 0.5 - rect.y) / rect.height * sh - 0.5).clamp(0.0, sh - 1.0);
                let px = sample(snapshot, sx, sy);
                let alpha = px[3] / 255.0 * opacity;
                let offset = (y * self.width + x) * 3;
                for channel in 0..3 {
                    self.rgb[offset + channel] =
                        px[channel] * opacity + self.rgb[offset + channel] * (1.0 - alpha);
                }
            }
        }
    }

    /// The 8-bit RGB value of one pixel, for assertions in tests.
    pub fn pixel(&self, x: usize, y: usize) -> [u8; 3] {
        let o = (y * self.width + x) * 3;
        [self.rgb[o], self.rgb[o + 1], self.rgb[o + 2]].map(|v| v.round().clamp(0.0, 255.0) as u8)
    }

    pub fn save_png(&self, path: &Path) -> Result<(), String> {
        let file = File::create(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let mut encoder =
            png::Encoder::new(BufWriter::new(file), self.width as u32, self.height as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
        let bytes: Vec<u8> = self
            .rgb
            .iter()
            .map(|v| v.round().clamp(0.0, 255.0) as u8)
            .collect();
        writer
            .write_image_data(&bytes)
            .map_err(|error| error.to_string())
    }
}

fn sample(snapshot: &ShmBufferSnapshot, x: f32, y: f32) -> [f32; 4] {
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = (
        (x0 + 1).min(snapshot.width() as usize - 1),
        (y0 + 1).min(snapshot.height() as usize - 1),
    );
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let fetch = |px: usize, py: usize| -> [f32; 4] {
        let o = (py * snapshot.width() as usize + px) * 4;
        let p = &snapshot.pixels()[o..o + 4];
        [
            f32::from(p[0]),
            f32::from(p[1]),
            f32::from(p[2]),
            f32::from(p[3]),
        ]
    };
    let (a, b, c, d) = (fetch(x0, y0), fetch(x1, y0), fetch(x0, y1), fetch(x1, y1));
    let mut out = [0.0; 4];
    for i in 0..4 {
        let top = a[i] + (b[i] - a[i]) * fx;
        let bottom = c[i] + (d[i] - c[i]) * fx;
        out[i] = top + (bottom - top) * fy;
    }
    out
}

/// A rounded panel in the Dock-surface recipe: premultiplied fill, with a
/// two-pixel edge band in the border color at reduced strength.
pub(crate) fn panel_snapshot(
    width: u32,
    height: u32,
    radius: f32,
    fill: [u8; 4],
    border: [u8; 4],
) -> ShmBufferSnapshot {
    let (w, h) = (width as usize, height as usize);
    let radius = radius.min(w as f32 / 2.0).min(h as f32 / 2.0);
    let mut pixels = vec![0_u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let dx = (radius - px).max(px - (w as f32 - radius)).max(0.0);
            let dy = (radius - py).max(py - (h as f32 - radius)).max(0.0);
            let coverage = (radius - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
            if coverage <= 0.0 {
                continue;
            }
            let edge = x < 2 || y < 2 || x + 2 >= w || y + 2 >= h;
            let (color, base_alpha) = if edge {
                (border, f32::from(border[3]) / 255.0)
            } else {
                (fill, f32::from(fill[3]) / 255.0)
            };
            let alpha = (base_alpha * coverage).clamp(0.0, 1.0);
            let a = (alpha * 255.0).round() as u8;
            let o = (y * w + x) * 4;
            for channel in 0..3 {
                pixels[o + channel] = (f32::from(color[channel]) * alpha).round() as u8;
            }
            pixels[o + 3] = a;
        }
    }
    ShmBufferSnapshot::from_rgba8(width, height, pixels).expect("panel dimensions are valid")
}

/// A Fluent glyph rendered from the repository's SVG source and tinted.
/// Uses `rsvg-convert` (as `tools/assets/render-fluent-symbols.sh` does).
pub(crate) fn glyph_snapshot(
    symbol: SymbolName,
    pixels: u32,
    color: [u8; 3],
) -> Result<ShmBufferSnapshot, String> {
    let source = symbol.source(SymbolVariant::Regular).source_path;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../Aurea-Design/symbols/source/fluent-ui")
        .join(source);
    let output = Command::new("rsvg-convert")
        .args(["-w", &pixels.to_string(), "-h", &pixels.to_string()])
        .arg(&path)
        .output()
        .map_err(|error| format!("rsvg-convert is required for glyphs: {error}"))?;
    if !output.status.success() {
        return Err(format!("rsvg-convert failed for {}", path.display()));
    }
    let decoder = png::Decoder::new(std::io::Cursor::new(output.stdout));
    let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
    let mut buffer = vec![0; reader.output_buffer_size().ok_or("glyph too large")?];
    let info = reader
        .next_frame(&mut buffer)
        .map_err(|error| error.to_string())?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return Err("unexpected glyph PNG format".to_owned());
    }
    let mut tinted = Vec::with_capacity(buffer.len());
    for pixel in buffer[..info.buffer_size()].chunks_exact(4) {
        let alpha = f32::from(pixel[3]) / 255.0;
        tinted.extend([
            (f32::from(color[0]) * alpha).round() as u8,
            (f32::from(color[1]) * alpha).round() as u8,
            (f32::from(color[2]) * alpha).round() as u8,
            pixel[3],
        ]);
    }
    ShmBufferSnapshot::from_rgba8(info.width, info.height, tinted)
}
