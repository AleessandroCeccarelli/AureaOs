// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Raster
// Copyright (C) 2026 Alessandro Ceccarelli

//! The finished product of every builder: owned, premultiplied RGBA8 pixels.

use std::fmt;

/// Largest side accepted, in pixels (a 4K panel at 4x fits with room to spare).
pub const MAX_SIDE: usize = 8192;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RasterSurfaceError {
    /// Width or height is zero.
    Empty,
    /// A side exceeds [`MAX_SIDE`].
    TooLarge,
    /// The pixel buffer is not `width * height * 4` bytes.
    LengthMismatch,
}

impl fmt::Display for RasterSurfaceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Empty => "raster surface has a zero dimension",
            Self::TooLarge => "raster surface exceeds the maximum size",
            Self::LengthMismatch => "raster pixel data does not match its dimensions",
        })
    }
}

impl std::error::Error for RasterSurfaceError {}

/// Tightly packed RGBA8 pixels with premultiplied alpha, row 0 at the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RasterSurface {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl RasterSurface {
    pub fn new(width: usize, height: usize, pixels: Vec<u8>) -> Result<Self, RasterSurfaceError> {
        if width == 0 || height == 0 {
            return Err(RasterSurfaceError::Empty);
        }
        if width > MAX_SIDE || height > MAX_SIDE {
            return Err(RasterSurfaceError::TooLarge);
        }
        if pixels.len() != width * height * 4 {
            return Err(RasterSurfaceError::LengthMismatch);
        }
        Ok(Self {
            width: width as u32,
            height: height as u32,
            pixels,
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn into_pixels(self) -> Vec<u8> {
        self.pixels
    }
}
