// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Validated snapshots of Wayland shared-memory buffers.

use sha2::{Digest, Sha256};
use std::{fmt, ptr};

use smithay::{
    reexports::wayland_server::protocol::{wl_buffer::WlBuffer, wl_shm::Format},
    wayland::shm::{BufferData, with_buffer_contents},
};

/// Maximum amount of client-controlled pixel data copied for one surface.
pub const MAX_SHM_SNAPSHOT_BYTES: usize = 256 * 1024 * 1024;

/// Pixel formats represented by an owned Wayland SHM snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShmPixelFormat {
    Argb8888,
    Xrgb8888,
    Rgba8888,
}

/// An owned, tightly packed copy of a client SHM buffer.
///
/// The copy is made while Smithay holds the SHM pool access callback. No
/// borrowed reference to client-writable memory escapes that callback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShmBufferSnapshot {
    width: u32,
    height: u32,
    format: ShmPixelFormat,
    pixels: Vec<u8>,
    content_fingerprint: Option<[u8; 32]>,
}

impl ShmBufferSnapshot {
    /// Copies a supported Wayland SHM buffer into compositor-owned memory.
    pub fn copy_from_wl_buffer(buffer: &WlBuffer) -> Result<Self, ShmBufferError> {
        with_buffer_contents(buffer, |pool, pool_len, metadata| {
            Self::copy_from_pool(pool, pool_len, metadata)
        })
        .map_err(|error| match error {
            smithay::wayland::shm::BufferAccessError::NotManaged => ShmBufferError::NotSharedMemory,
            other => ShmBufferError::BufferAccess(format!("{other:?}")),
        })?
    }

    fn copy_from_pool(
        pool: *const u8,
        pool_len: usize,
        metadata: BufferData,
    ) -> Result<Self, ShmBufferError> {
        let format = match metadata.format {
            Format::Argb8888 => ShmPixelFormat::Argb8888,
            Format::Xrgb8888 => ShmPixelFormat::Xrgb8888,
            _ => return Err(ShmBufferError::UnsupportedFormat),
        };

        let layout = ValidatedLayout::new(
            metadata.offset,
            metadata.width,
            metadata.height,
            metadata.stride,
            pool_len,
        )?;

        if pool.is_null() {
            return Err(ShmBufferError::InvalidPool);
        }

        let mut pixels = vec![0; layout.packed_len];
        for row in 0..layout.height {
            let source_offset = layout.offset + row * layout.stride;
            let destination_offset = row * layout.row_bytes;

            // SAFETY: the source range was checked against pool_len above.
            // Smithay guarantees the pointer remains valid for this callback.
            // A raw copy is used deliberately: client-writable SHM is never
            // exposed as a Rust slice or reference.
            unsafe {
                ptr::copy_nonoverlapping(
                    pool.add(source_offset),
                    pixels.as_mut_ptr().add(destination_offset),
                    layout.row_bytes,
                );
            }
        }

        Ok(Self {
            width: layout.width as u32,
            height: layout.height as u32,
            format,
            pixels,
            content_fingerprint: None,
        })
    }

    /// Creates an owned RGBA8 snapshot for compositor-generated pixel data.
    pub(crate) fn from_rgba8(
        width: u32,
        height: u32,
        pixels: Vec<u8>,
    ) -> Result<Self, ShmBufferError> {
        if width == 0 || height == 0 {
            return Err(ShmBufferError::InvalidDimensions);
        }

        let expected_len = usize::try_from(width)
            .ok()
            .and_then(|width| {
                usize::try_from(height)
                    .ok()
                    .and_then(|height| width.checked_mul(height))
            })
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or(ShmBufferError::SnapshotTooLarge)?;

        if expected_len > MAX_SHM_SNAPSHOT_BYTES {
            return Err(ShmBufferError::SnapshotTooLarge);
        }
        if pixels.len() != expected_len {
            return Err(ShmBufferError::InvalidPixelData);
        }

        let content_fingerprint = Some(Self::fingerprint(width, height, &pixels));
        Ok(Self {
            width,
            height,
            format: ShmPixelFormat::Rgba8888,
            pixels,
            content_fingerprint,
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn format(&self) -> ShmPixelFormat {
        self.format
    }

    /// Returns tightly packed bytes in the current pixel format.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Returns a stable identity for normalized RGBA8 content.
    pub(crate) fn content_fingerprint(&self) -> &[u8; 32] {
        self.content_fingerprint
            .as_ref()
            .expect("RGBA8 snapshots always carry a content fingerprint")
    }

    fn fingerprint(width: u32, height: u32, pixels: &[u8]) -> [u8; 32] {
        let mut hasher = Sha256::new();
        hasher.update(width.to_ne_bytes());
        hasher.update(height.to_ne_bytes());
        hasher.update(pixels);
        hasher.finalize().into()
    }

    /// Creates a bounded RGBA thumbnail while preserving the source aspect ratio.
    ///
    /// Nearest-neighbour sampling keeps this operation deterministic and bounds
    /// the allocation independently of the client-provided source dimensions.
    pub fn thumbnail(&self, max_width: u32, max_height: u32) -> Result<Self, ShmBufferError> {
        if max_width == 0 || max_height == 0 || self.width == 0 || self.height == 0 {
            return Err(ShmBufferError::InvalidDimensions);
        }

        let scale = (f64::from(max_width) / f64::from(self.width))
            .min(f64::from(max_height) / f64::from(self.height))
            .min(1.0);
        let width = (f64::from(self.width) * scale).floor().max(1.0) as u32;
        let height = (f64::from(self.height) * scale).floor().max(1.0) as u32;
        let output_len = usize::try_from(width)
            .ok()
            .and_then(|w| usize::try_from(height).ok().and_then(|h| w.checked_mul(h)))
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or(ShmBufferError::SnapshotTooLarge)?;
        if output_len > MAX_SHM_SNAPSHOT_BYTES {
            return Err(ShmBufferError::SnapshotTooLarge);
        }

        // Convert only sampled pixels. Cloning and converting the complete
        // client buffer here would duplicate potentially hundreds of MiB on
        // every Overview frame, even though the final thumbnail is tiny.
        let mut pixels = vec![0_u8; output_len];
        for y in 0..height {
            let source_y = (u64::from(y) * u64::from(self.height) / u64::from(height)) as u32;
            for x in 0..width {
                let source_x = (u64::from(x) * u64::from(self.width) / u64::from(width)) as u32;
                let source_offset =
                    ((source_y as usize * self.width as usize) + source_x as usize) * 4;
                let target_offset = ((y as usize * width as usize) + x as usize) * 4;
                let target = &mut pixels[target_offset..target_offset + 4];

                match self.format {
                    ShmPixelFormat::Rgba8888 => {
                        target.copy_from_slice(&self.pixels[source_offset..source_offset + 4]);
                    }
                    ShmPixelFormat::Argb8888 | ShmPixelFormat::Xrgb8888 => {
                        let value = u32::from_ne_bytes([
                            self.pixels[source_offset],
                            self.pixels[source_offset + 1],
                            self.pixels[source_offset + 2],
                            self.pixels[source_offset + 3],
                        ]);
                        target[0] = ((value >> 16) & 0xff) as u8;
                        target[1] = ((value >> 8) & 0xff) as u8;
                        target[2] = (value & 0xff) as u8;
                        target[3] = if self.format == ShmPixelFormat::Argb8888 {
                            ((value >> 24) & 0xff) as u8
                        } else {
                            0xff
                        };
                    }
                }
            }
        }

        Self::from_rgba8(width, height, pixels)
    }

    /// Converts this owned snapshot in place to tightly packed RGBA8888.
    ///
    /// Wayland ARGB8888 and XRGB8888 are native-endian 32-bit values. On
    /// little-endian systems their byte order is BGRA and BGRX respectively.
    /// Conversion happens in the existing allocation to avoid doubling the
    /// memory used by a client-controlled SHM buffer.
    pub fn into_rgba8(mut self) -> Self {
        if self.format == ShmPixelFormat::Rgba8888 {
            if self.content_fingerprint.is_none() {
                self.content_fingerprint =
                    Some(Self::fingerprint(self.width, self.height, &self.pixels));
            }
            return self;
        }

        let has_alpha = self.format == ShmPixelFormat::Argb8888;
        for pixel in self.pixels.as_chunks_mut::<4>().0 {
            let value = u32::from_ne_bytes([pixel[0], pixel[1], pixel[2], pixel[3]]);
            pixel[0] = ((value >> 16) & 0xff) as u8;
            pixel[1] = ((value >> 8) & 0xff) as u8;
            pixel[2] = (value & 0xff) as u8;
            pixel[3] = if has_alpha {
                ((value >> 24) & 0xff) as u8
            } else {
                0xff
            };
        }

        self.format = ShmPixelFormat::Rgba8888;
        self.content_fingerprint = Some(Self::fingerprint(self.width, self.height, &self.pixels));
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShmBufferError {
    NotSharedMemory,
    BufferAccess(String),
    UnsupportedFormat,
    InvalidDimensions,
    InvalidStride,
    InvalidPool,
    OutOfBounds,
    SnapshotTooLarge,
    InvalidPixelData,
}

impl fmt::Display for ShmBufferError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Wayland SHM buffer error: {self:?}")
    }
}

impl std::error::Error for ShmBufferError {}

#[derive(Debug)]
struct ValidatedLayout {
    offset: usize,
    width: usize,
    height: usize,
    stride: usize,
    row_bytes: usize,
    packed_len: usize,
}

impl ValidatedLayout {
    fn new(
        offset: i32,
        width: i32,
        height: i32,
        stride: i32,
        pool_len: usize,
    ) -> Result<Self, ShmBufferError> {
        if offset < 0 || width <= 0 || height <= 0 {
            return Err(ShmBufferError::InvalidDimensions);
        }

        let offset = usize::try_from(offset).map_err(|_| ShmBufferError::InvalidDimensions)?;
        let width = usize::try_from(width).map_err(|_| ShmBufferError::InvalidDimensions)?;
        let height = usize::try_from(height).map_err(|_| ShmBufferError::InvalidDimensions)?;
        let stride = usize::try_from(stride).map_err(|_| ShmBufferError::InvalidStride)?;
        let row_bytes = width
            .checked_mul(4)
            .ok_or(ShmBufferError::SnapshotTooLarge)?;

        if stride < row_bytes {
            return Err(ShmBufferError::InvalidStride);
        }

        let packed_len = row_bytes
            .checked_mul(height)
            .ok_or(ShmBufferError::SnapshotTooLarge)?;
        if packed_len > MAX_SHM_SNAPSHOT_BYTES {
            return Err(ShmBufferError::SnapshotTooLarge);
        }

        let last_row_offset = (height - 1)
            .checked_mul(stride)
            .and_then(|value| offset.checked_add(value))
            .ok_or(ShmBufferError::OutOfBounds)?;
        let required_end = last_row_offset
            .checked_add(row_bytes)
            .ok_or(ShmBufferError::OutOfBounds)?;

        if required_end > pool_len {
            return Err(ShmBufferError::OutOfBounds);
        }

        Ok(Self {
            offset,
            width,
            height,
            stride,
            row_bytes,
            packed_len,
        })
    }
}

#[cfg(test)]
#[path = "../../tests/unit/render/shm_buffer_tests.rs"]
mod tests;
