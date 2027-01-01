// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owned pixels produced by the software scene renderer.

use super::RenderTarget;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderedPixelFormat {
    /// Premultiplied BGRA bytes, suitable as an in-memory composition target.
    Bgra8888Premultiplied,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderedFrame {
    target: RenderTarget,
    stride: u32,
    pixels: Vec<u8>,
}

impl RenderedFrame {
    pub(super) fn new(target: RenderTarget, pixels: Vec<u8>) -> Self {
        Self {
            target,
            stride: target.pixel_width() * 4,
            pixels,
        }
    }

    pub const fn target(&self) -> RenderTarget {
        self.target
    }

    pub const fn stride(&self) -> u32 {
        self.stride
    }

    pub const fn format(&self) -> RenderedPixelFormat {
        RenderedPixelFormat::Bgra8888Premultiplied
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn row(&self, y: u32) -> Option<&[u8]> {
        if y >= self.target.pixel_height() {
            return None;
        }
        let start = usize::try_from(y).ok()?.checked_mul(self.stride as usize)?;
        let end = start.checked_add(self.stride as usize)?;
        self.pixels.get(start..end)
    }
}
