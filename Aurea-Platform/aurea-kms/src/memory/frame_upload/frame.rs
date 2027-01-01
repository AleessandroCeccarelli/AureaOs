// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use super::KmsFrameUploadError;

/// Borrowed CPU frame with tightly specified BGRA8888 byte ordering.
#[derive(Debug, Clone, Copy)]
pub struct KmsCpuFrame<'a> {
    width: u32,
    height: u32,
    stride: usize,
    pixels: &'a [u8],
}

impl<'a> KmsCpuFrame<'a> {
    pub fn new(
        width: u32,
        height: u32,
        stride: usize,
        pixels: &'a [u8],
    ) -> Result<Self, KmsFrameUploadError> {
        let minimum_stride = (width as usize)
            .checked_mul(4)
            .ok_or(KmsFrameUploadError::InvalidSourceFrame)?;
        let required = (height as usize - 1)
            .checked_mul(stride)
            .and_then(|last_row| last_row.checked_add(minimum_stride))
            .ok_or(KmsFrameUploadError::InvalidSourceFrame)?;
        if width == 0 || height == 0 || stride < minimum_stride || pixels.len() < required {
            return Err(KmsFrameUploadError::InvalidSourceFrame);
        }
        Ok(Self {
            width,
            height,
            stride,
            pixels,
        })
    }

    pub const fn width(self) -> u32 {
        self.width
    }
    pub const fn height(self) -> u32 {
        self.height
    }
    pub const fn stride(self) -> usize {
        self.stride
    }
    pub const fn pixels(self) -> &'a [u8] {
        self.pixels
    }
}
