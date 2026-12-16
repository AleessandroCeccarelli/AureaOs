// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal software renderer
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded CPU renderer for a terminal draw plan.
//!
//! Font shaping/rasterization is injected through private Aurea backend
//! contracts so this crate does not select or bundle a font engine. The
//! renderer remains responsible for pixel composition and terminal decoration.

use crate::{
    Color, ShapedTextRun, TerminalRenderPlan, TextDirection, TextRunError, TextShaper,
    build_text_runs,
};
use aurea_terminal_screen::UnderlineStyle;

/// Pixel dimensions and cell metrics for one render target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderMetrics {
    pub width: u32,
    pub height: u32,
    pub cell_width: u16,
    pub cell_height: u16,
    pub baseline: u16,
}

impl RenderMetrics {
    pub fn validate(self) -> Result<Self, RenderError> {
        if self.width == 0 || self.height == 0 || self.cell_width == 0 || self.cell_height == 0 {
            return Err(RenderError::InvalidMetrics);
        }
        let bytes = u64::from(self.width)
            .checked_mul(u64::from(self.height))
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or(RenderError::TargetTooLarge)?;
        if bytes > MAX_RENDER_BYTES as u64 {
            return Err(RenderError::TargetTooLarge);
        }
        Ok(self)
    }
}

/// Maximum single-frame allocation (64 MiB).
pub const MAX_RENDER_BYTES: usize = 64 * 1024 * 1024;
/// Maximum decoded storage for one glyph image (4 MiB).
pub const MAX_GLYPH_BYTES: usize = 4 * 1024 * 1024;

/// Pixel encoding returned by a font backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlyphPixelFormat {
    /// One alpha-coverage byte per pixel; the terminal cell foreground is applied.
    Alpha8,
    /// Straight-alpha RGBA source bytes; used for color glyphs such as emoji.
    Rgba8,
}

/// Bounded glyph image with explicit pixel semantics and placement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlyphBitmap {
    pub width: u16,
    pub height: u16,
    pub bearing_x: i16,
    pub bearing_y: i16,
    pub format: GlyphPixelFormat,
    pub pixels: Vec<u8>,
}

impl GlyphBitmap {
    pub fn validate(&self) -> Result<(), RenderError> {
        if self.width == 0 || self.height == 0 {
            return Err(RenderError::InvalidGlyph);
        }
        let channels = match self.format {
            GlyphPixelFormat::Alpha8 => 1usize,
            GlyphPixelFormat::Rgba8 => 4usize,
        };
        let expected = usize::from(self.width)
            .checked_mul(usize::from(self.height))
            .and_then(|pixels| pixels.checked_mul(channels))
            .ok_or(RenderError::InvalidGlyph)?;
        if expected > MAX_GLYPH_BYTES || expected != self.pixels.len() {
            return Err(RenderError::InvalidGlyph);
        }
        Ok(())
    }
}

/// Font backend contract. Implementations must shape a complete grapheme
/// cluster; never split emoji ZWJ sequences or combining sequences by bytes.
pub trait GlyphRasterizer {
    fn rasterize(
        &mut self,
        grapheme: &str,
        bold: bool,
        italic: bool,
        cell_width: u16,
        cell_height: u16,
    ) -> Result<Option<GlyphBitmap>, RenderError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderError {
    InvalidMetrics,
    TargetTooLarge,
    InvalidGlyph,
    RasterizerFailure,
    ShaperFailure,
    InvalidShapedRun,
}

/// Owned premultiplied-alpha RGBA frame, ready for Wayland SHM conversion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoftwareFrame {
    pub width: u32,
    pub height: u32,
    pixels: Vec<u8>,
}

impl SoftwareFrame {
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
    pub fn pixels_mut(&mut self) -> &mut [u8] {
        &mut self.pixels
    }
    pub fn stride(&self) -> u32 {
        self.width.saturating_mul(4)
    }
}

pub struct SoftwareRenderer<R> {
    rasterizer: R,
}

impl<R> SoftwareRenderer<R> {
    pub fn new(rasterizer: R) -> Self {
        Self { rasterizer }
    }

    /// Mutable access to the font backend, for size changes between frames.
    pub fn rasterizer_mut(&mut self) -> &mut R {
        &mut self.rasterizer
    }
}

impl<R: GlyphRasterizer> SoftwareRenderer<R> {
    /// Render a complete terminal surface into a bounded RGBA frame.
    pub fn render(
        &mut self,
        plan: &TerminalRenderPlan,
        metrics: RenderMetrics,
    ) -> Result<SoftwareFrame, RenderError> {
        let metrics = metrics.validate()?;
        let byte_len = (u64::from(metrics.width) * u64::from(metrics.height) * 4) as usize;
        let mut frame = SoftwareFrame {
            width: metrics.width,
            height: metrics.height,
            pixels: vec![0; byte_len],
        };
        fill_rect(
            &mut frame,
            0,
            0,
            metrics.width,
            metrics.height,
            plan.background,
        );

        for (row_index, row) in plan.rows.iter().enumerate() {
            let y = (row_index as u32).saturating_mul(u32::from(metrics.cell_height));
            if y >= metrics.height {
                break;
            }
            for cell in &row.cells {
                let x = (cell.column as u32).saturating_mul(u32::from(metrics.cell_width));
                if x >= metrics.width {
                    break;
                }
                let span = if cell.width == aurea_terminal_screen::CellWidth::Double {
                    2
                } else {
                    1
                };
                let cell_pixels = u32::from(metrics.cell_width).saturating_mul(span);
                fill_rect(
                    &mut frame,
                    x,
                    y,
                    cell_pixels,
                    u32::from(metrics.cell_height),
                    cell.background,
                );

                if cell.hidden
                    || cell.text.trim().is_empty()
                    || cell.width == aurea_terminal_screen::CellWidth::Continuation
                {
                    continue;
                }

                if let Some(bitmap) = self.rasterizer.rasterize(
                    &cell.text,
                    cell.bold,
                    cell.italic,
                    (cell_pixels.min(u32::from(u16::MAX))) as u16,
                    metrics.cell_height,
                )? {
                    bitmap.validate()?;
                    let glyph_x = x.saturating_add_signed(i32::from(bitmap.bearing_x));
                    let glyph_y = y
                        .saturating_add_signed(i32::from(metrics.baseline))
                        .saturating_sub(u32::from(bitmap.bearing_y.max(0) as u16));
                    blend_glyph(&mut frame, glyph_x, glyph_y, &bitmap, cell.foreground);
                }

                let decoration_y = y
                    .saturating_add(u32::from(metrics.baseline))
                    .min(metrics.height.saturating_sub(1));
                match cell.underline {
                    UnderlineStyle::None => {}
                    UnderlineStyle::Single
                    | UnderlineStyle::Curly
                    | UnderlineStyle::Dotted
                    | UnderlineStyle::Dashed => {
                        fill_rect(&mut frame, x, decoration_y, cell_pixels, 1, cell.foreground);
                    }
                    UnderlineStyle::Double => {
                        fill_rect(
                            &mut frame,
                            x,
                            decoration_y.saturating_sub(2),
                            cell_pixels,
                            1,
                            cell.foreground,
                        );
                        fill_rect(&mut frame, x, decoration_y, cell_pixels, 1, cell.foreground);
                    }
                }
                if cell.strike {
                    fill_rect(
                        &mut frame,
                        x,
                        y.saturating_add(u32::from(metrics.cell_height) / 2),
                        cell_pixels,
                        1,
                        cell.foreground,
                    );
                }
            }
        }

        if let Some((cursor_row, cursor_column)) = plan.cursor {
            let x = (cursor_column as u32).saturating_mul(u32::from(metrics.cell_width));
            let y = (cursor_row as u32).saturating_mul(u32::from(metrics.cell_height));
            if x < metrics.width && y < metrics.height {
                let cursor_color = Color::rgba(
                    plan.foreground.red,
                    plan.foreground.green,
                    plan.foreground.blue,
                    180,
                );
                let width = u32::from(metrics.cell_width).min(metrics.width - x);
                let height = u32::from(metrics.cell_height).min(metrics.height - y);
                // A hollow cursor preserves the glyph beneath it.
                fill_rect(&mut frame, x, y, width, 1, cursor_color);
                if height > 1 {
                    fill_rect(&mut frame, x, y + height - 1, width, 1, cursor_color);
                }
                if height > 2 {
                    fill_rect(&mut frame, x, y + 1, 1, height - 2, cursor_color);
                    if width > 1 {
                        fill_rect(
                            &mut frame,
                            x + width - 1,
                            y + 1,
                            1,
                            height - 2,
                            cursor_color,
                        );
                    }
                }
            }
        }

        Ok(frame)
    }
}

/// Row/run renderer path. Unlike the prototype grapheme renderer, this path
/// shapes complete style-homogeneous runs and maps returned clusters back to
/// the terminal grid. It remains optional until a production font adapter is
/// selected and wired by the application.
impl<S: TextShaper> SoftwareRenderer<S> {
    pub fn render_shaped(
        &mut self,
        plan: &TerminalRenderPlan,
        metrics: RenderMetrics,
        direction: TextDirection,
    ) -> Result<SoftwareFrame, RenderError> {
        let metrics = metrics.validate()?;
        let byte_len = (u64::from(metrics.width) * u64::from(metrics.height) * 4) as usize;
        let mut frame = SoftwareFrame {
            width: metrics.width,
            height: metrics.height,
            pixels: vec![0; byte_len],
        };
        fill_rect(
            &mut frame,
            0,
            0,
            metrics.width,
            metrics.height,
            plan.background,
        );

        for (row_index, row) in plan.rows.iter().enumerate() {
            let y = (row_index as u32).saturating_mul(u32::from(metrics.cell_height));
            if y >= metrics.height {
                break;
            }

            // Cell backgrounds and terminal decorations remain owned by Aurea.
            for cell in &row.cells {
                let x = (cell.column as u32).saturating_mul(u32::from(metrics.cell_width));
                if x >= metrics.width {
                    break;
                }
                let span = if cell.width == aurea_terminal_screen::CellWidth::Double {
                    2
                } else {
                    1
                };
                let cell_pixels = u32::from(metrics.cell_width).saturating_mul(span);
                fill_rect(
                    &mut frame,
                    x,
                    y,
                    cell_pixels,
                    u32::from(metrics.cell_height),
                    cell.background,
                );
                if cell.hidden || cell.width == aurea_terminal_screen::CellWidth::Continuation {
                    continue;
                }
                let decoration_y = y
                    .saturating_add(u32::from(metrics.baseline))
                    .min(metrics.height.saturating_sub(1));
                match cell.underline {
                    UnderlineStyle::None => {}
                    UnderlineStyle::Single
                    | UnderlineStyle::Curly
                    | UnderlineStyle::Dotted
                    | UnderlineStyle::Dashed => {
                        fill_rect(&mut frame, x, decoration_y, cell_pixels, 1, cell.foreground);
                    }
                    UnderlineStyle::Double => {
                        fill_rect(
                            &mut frame,
                            x,
                            decoration_y.saturating_sub(2),
                            cell_pixels,
                            1,
                            cell.foreground,
                        );
                        fill_rect(&mut frame, x, decoration_y, cell_pixels, 1, cell.foreground);
                    }
                }
                if cell.strike {
                    fill_rect(
                        &mut frame,
                        x,
                        y.saturating_add(u32::from(metrics.cell_height) / 2),
                        cell_pixels,
                        1,
                        cell.foreground,
                    );
                }
            }

            for run in build_text_runs(row, direction) {
                run.validate().map_err(|_| RenderError::InvalidShapedRun)?;
                let shaped = self.shape_checked(&run, metrics.cell_width, metrics.cell_height)?;
                for glyph in &shaped.glyphs {
                    let origin_x = glyph.origin_x_26_6.div_euclid(64);
                    let origin_y = glyph.origin_y_26_6.div_euclid(64);
                    let glyph_x = (run.start_column as i64 * i64::from(metrics.cell_width))
                        .saturating_add(i64::from(origin_x))
                        .saturating_add(i64::from(glyph.image.bearing_x));
                    let glyph_y = i64::from(y)
                        .saturating_add(i64::from(metrics.baseline))
                        .saturating_sub(i64::from(glyph.image.bearing_y))
                        .saturating_add(i64::from(origin_y));
                    if glyph_x < 0 || glyph_y < 0 {
                        continue;
                    }
                    blend_glyph_with_opacity(
                        &mut frame,
                        glyph_x.min(i64::from(u32::MAX)) as u32,
                        glyph_y.min(i64::from(u32::MAX)) as u32,
                        &glyph.image,
                        run.style.foreground,
                        if run.style.faint { 128 } else { 255 },
                    );
                }
            }
        }

        if let Some((cursor_row, cursor_column)) = plan.cursor {
            let x = (cursor_column as u32).saturating_mul(u32::from(metrics.cell_width));
            let y = (cursor_row as u32).saturating_mul(u32::from(metrics.cell_height));
            if x < metrics.width && y < metrics.height {
                let cursor_color = Color::rgba(
                    plan.foreground.red,
                    plan.foreground.green,
                    plan.foreground.blue,
                    180,
                );
                let width = u32::from(metrics.cell_width).min(metrics.width - x);
                let height = u32::from(metrics.cell_height).min(metrics.height - y);
                fill_rect(&mut frame, x, y, width, 1, cursor_color);
                if height > 1 {
                    fill_rect(&mut frame, x, y + height - 1, width, 1, cursor_color);
                }
                if height > 2 {
                    fill_rect(&mut frame, x, y + 1, 1, height - 2, cursor_color);
                    if width > 1 {
                        fill_rect(
                            &mut frame,
                            x + width - 1,
                            y + 1,
                            1,
                            height - 2,
                            cursor_color,
                        );
                    }
                }
            }
        }
        Ok(frame)
    }

    fn shape_checked(
        &mut self,
        run: &crate::TextRun<'_>,
        cell_width: u16,
        cell_height: u16,
    ) -> Result<ShapedTextRun, RenderError> {
        let shaped = self
            .rasterizer
            .shape(run, cell_width, cell_height)
            .map_err(|_| RenderError::ShaperFailure)?;
        shaped.validate(run).map_err(|error| match error {
            TextRunError::InvalidGlyphImage => RenderError::InvalidGlyph,
            _ => RenderError::InvalidShapedRun,
        })?;
        Ok(shaped)
    }
}

fn fill_rect(frame: &mut SoftwareFrame, x: u32, y: u32, width: u32, height: u32, color: Color) {
    let right = x.saturating_add(width).min(frame.width);
    let bottom = y.saturating_add(height).min(frame.height);
    for py in y.min(frame.height)..bottom {
        for px in x.min(frame.width)..right {
            let index = ((py * frame.width + px) * 4) as usize;
            blend_pixel(&mut frame.pixels[index..index + 4], color, 255);
        }
    }
}

fn blend_glyph(frame: &mut SoftwareFrame, x: u32, y: u32, bitmap: &GlyphBitmap, color: Color) {
    blend_glyph_with_opacity(frame, x, y, bitmap, color, 255);
}

fn blend_glyph_with_opacity(
    frame: &mut SoftwareFrame,
    x: u32,
    y: u32,
    bitmap: &GlyphBitmap,
    color: Color,
    opacity: u8,
) {
    let color = Color::rgba(
        color.red,
        color.green,
        color.blue,
        (u16::from(color.alpha) * u16::from(opacity) / 255) as u8,
    );
    for gy in 0..u32::from(bitmap.height) {
        for gx in 0..u32::from(bitmap.width) {
            let px = x.saturating_add(gx);
            let py = y.saturating_add(gy);
            if px >= frame.width || py >= frame.height {
                continue;
            }
            let pixel_index = (gy * u32::from(bitmap.width) + gx) as usize;
            let index = ((py * frame.width + px) * 4) as usize;
            match bitmap.format {
                GlyphPixelFormat::Alpha8 => {
                    let coverage = bitmap.pixels[pixel_index];
                    if coverage != 0 {
                        blend_pixel(&mut frame.pixels[index..index + 4], color, coverage);
                    }
                }
                GlyphPixelFormat::Rgba8 => {
                    let source = pixel_index * 4;
                    blend_rgba_pixel(
                        &mut frame.pixels[index..index + 4],
                        &bitmap.pixels[source..source + 4],
                        opacity,
                    );
                }
            }
        }
    }
}

/// Composite one straight-alpha RGBA glyph pixel over the terminal frame.
fn blend_rgba_pixel(destination: &mut [u8], source: &[u8], opacity: u8) {
    let alpha = u32::from(source[3]) * u32::from(opacity) / 255;
    if alpha == 0 {
        return;
    }
    let inverse = 255 - alpha;
    for channel in 0..3 {
        destination[channel] = ((u32::from(source[channel]) * alpha
            + u32::from(destination[channel]) * inverse)
            / 255) as u8;
    }
    destination[3] = (alpha + u32::from(destination[3]) * inverse / 255) as u8;
}

fn blend_pixel(destination: &mut [u8], source: Color, coverage: u8) {
    let alpha = (u16::from(source.alpha) * u16::from(coverage) / 255) as u32;
    let inverse = 255 - alpha;
    for (channel, value) in [source.red, source.green, source.blue]
        .into_iter()
        .enumerate()
    {
        destination[channel] =
            ((u32::from(value) * alpha + u32::from(destination[channel]) * inverse) / 255) as u8;
    }
    destination[3] = (alpha + u32::from(destination[3]) * inverse / 255) as u8;
}
