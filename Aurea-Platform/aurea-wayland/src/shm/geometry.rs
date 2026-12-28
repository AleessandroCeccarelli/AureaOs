// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Validation of a buffer rectangle against its pool.

use super::{format::ShmFormat, limits::MAX_SHM_BUFFER_DIMENSION};

/// Why a buffer rectangle was refused. Every case is the client's mistake
/// and maps to `wl_shm.error.invalid_stride`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeometryError {
    NegativeOffset,
    EmptyOrNegativeSize,
    TooLarge,
    StrideTooSmall,
    OutsidePool,
}

/// A validated rectangle of 32-bit pixels inside a pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShmBufferGeometry {
    offset: u64,
    width: u32,
    height: u32,
    stride: u32,
}

impl ShmBufferGeometry {
    /// Checks protocol values; nothing is trusted and nothing can overflow.
    pub fn new(
        offset: i32,
        width: i32,
        height: i32,
        stride: i32,
        format: ShmFormat,
        pool_size: u64,
    ) -> Result<Self, GeometryError> {
        let offset = u64::try_from(offset).map_err(|_| GeometryError::NegativeOffset)?;
        let (width, height) = match (u32::try_from(width), u32::try_from(height)) {
            (Ok(w), Ok(h)) if w > 0 && h > 0 => (w, h),
            _ => return Err(GeometryError::EmptyOrNegativeSize),
        };
        if width > MAX_SHM_BUFFER_DIMENSION || height > MAX_SHM_BUFFER_DIMENSION {
            return Err(GeometryError::TooLarge);
        }
        let row_bytes = u64::from(width) * u64::from(format.bytes_per_pixel());
        let stride = u32::try_from(stride).map_err(|_| GeometryError::StrideTooSmall)?;
        if u64::from(stride) < row_bytes {
            return Err(GeometryError::StrideTooSmall);
        }
        let end = u64::from(stride)
            .checked_mul(u64::from(height) - 1)
            .and_then(|rows| rows.checked_add(row_bytes))
            .and_then(|len| len.checked_add(offset))
            .ok_or(GeometryError::OutsidePool)?;
        if end > pool_size {
            return Err(GeometryError::OutsidePool);
        }
        Ok(Self {
            offset,
            width,
            height,
            stride,
        })
    }

    pub const fn offset(&self) -> u64 {
        self.offset
    }

    pub const fn width(&self) -> u32 {
        self.width
    }

    pub const fn height(&self) -> u32 {
        self.height
    }

    pub const fn stride(&self) -> u32 {
        self.stride
    }

    /// Bytes from the first pixel to the end of the last row's pixels.
    pub fn byte_len(&self, format: ShmFormat) -> u64 {
        u64::from(self.stride) * (u64::from(self.height) - 1)
            + u64::from(self.width) * u64::from(format.bytes_per_pixel())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/shm_geometry_tests.rs"]
mod tests;
