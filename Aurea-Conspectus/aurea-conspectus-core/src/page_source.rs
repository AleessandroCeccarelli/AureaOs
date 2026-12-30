// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::{PageSize, Rotation};

/// Largest rendered page, in pixels (64 megapixels).
pub const MAX_RENDER_PIXELS: u64 = 64 * 1024 * 1024;
/// Largest side of a rendered page, in pixels.
pub const MAX_RENDER_SIDE: u32 = 16_384;

/// A rendered page: tightly packed, opaque RGBA, top row first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RasterPage {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl RasterPage {
    /// Wraps pixels; `None` when the buffer does not match the size.
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Option<Self> {
        let expected = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?;
        (width > 0 && height > 0 && rgba.len() == expected).then_some(Self {
            width,
            height,
            rgba,
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    /// The page turned clockwise.
    pub fn rotated(&self, rotation: Rotation) -> Self {
        let (w, h) = (self.width as usize, self.height as usize);
        let (new_w, new_h) = if rotation.swaps_axes() {
            (h, w)
        } else {
            (w, h)
        };
        let mut out = vec![0u8; self.rgba.len()];
        for y in 0..h {
            for x in 0..w {
                let (nx, ny) = match rotation {
                    Rotation::None => (x, y),
                    Rotation::Quarter => (h - 1 - y, x),
                    Rotation::Half => (w - 1 - x, h - 1 - y),
                    Rotation::ThreeQuarters => (y, w - 1 - x),
                };
                let from = (y * w + x) * 4;
                let to = (ny * new_w + nx) * 4;
                out[to..to + 4].copy_from_slice(&self.rgba[from..from + 4]);
            }
        }
        Self {
            width: new_w as u32,
            height: new_h as u32,
            rgba: out,
        }
    }
}

/// Why a page could not be rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderError {
    /// The page number does not exist.
    NoSuchPage,
    /// The result would be larger than `MAX_RENDER_PIXELS` / `MAX_RENDER_SIDE`,
    /// or the scale is not a usable number.
    TooLarge,
    /// The back end failed.
    Backend,
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NoSuchPage => "the page does not exist",
            Self::TooLarge => "the page is too large to show at this zoom",
            Self::Backend => "the page could not be drawn",
        })
    }
}

impl std::error::Error for RenderError {}

/// A document that can draw its pages. Back ends (PDF, later others)
/// implement this; the interface only knows this contract.
pub trait PageSource {
    fn page_count(&self) -> usize;

    /// Page size in device-independent pixels (1/96 inch), before rotation.
    fn page_size(&self, page: usize) -> Option<PageSize>;

    /// Draws `page` (0-based) on white at `scale` (1.0 = `page_size`).
    /// Rotation is applied by the caller with [`RasterPage::rotated`].
    /// Call from a worker thread.
    fn render(&self, page: usize, scale: f32) -> Result<RasterPage, RenderError>;
}

/// The pixel size `size` takes at `scale`, or `None` when it exceeds the limits.
pub fn render_dimensions(size: PageSize, scale: f32) -> Option<(u32, u32)> {
    if !scale.is_finite() || scale <= 0.0 || !size.width.is_finite() || !size.height.is_finite() {
        return None;
    }
    let width = (size.width * scale).round().max(1.0);
    let height = (size.height * scale).round().max(1.0);
    if width > MAX_RENDER_SIDE as f32 || height > MAX_RENDER_SIDE as f32 {
        return None;
    }
    let (width, height) = (width as u32, height as u32);
    (u64::from(width) * u64::from(height) <= MAX_RENDER_PIXELS).then_some((width, height))
}
