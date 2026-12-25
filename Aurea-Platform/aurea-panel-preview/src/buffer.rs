// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owned premultiplied RGBA8 pixels, standing in for the compositor's
//! `ShmBufferSnapshot` (which is tied to legacy compositor backend's Wayland buffer types).

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShmBufferSnapshot {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl ShmBufferSnapshot {
    pub(crate) fn from_rgba8(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self, String> {
        if width == 0 || height == 0 {
            return Err("snapshot has zero dimensions".to_owned());
        }
        if pixels.len() != width as usize * height as usize * 4 {
            return Err("pixel data does not match the dimensions".to_owned());
        }
        Ok(Self {
            width,
            height,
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
}
