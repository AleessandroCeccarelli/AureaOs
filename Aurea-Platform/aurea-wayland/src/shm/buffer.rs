// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! One `wl_buffer` backed by a region of a pool.

use super::{
    format::ShmFormat,
    geometry::ShmBufferGeometry,
    pixels::{ShmPixels, ShmReadError},
    pool::ShmBufferSlot,
};

/// What a renderer may know about a buffer without reading it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShmBufferInfo {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub format: ShmFormat,
}

#[derive(Debug)]
struct ShmBufferContent {
    slot: ShmBufferSlot,
    geometry: ShmBufferGeometry,
    format: ShmFormat,
}

/// Object data of a `wl_buffer` created by `wl_shm_pool.create_buffer`.
/// A refused request still creates an object, which is then empty.
#[derive(Debug, Default)]
pub struct ShmBufferObjectData {
    content: Option<ShmBufferContent>,
}

impl ShmBufferObjectData {
    pub(super) fn new(slot: ShmBufferSlot, geometry: ShmBufferGeometry, format: ShmFormat) -> Self {
        Self {
            content: Some(ShmBufferContent {
                slot,
                geometry,
                format,
            }),
        }
    }

    pub(super) fn refused() -> Self {
        Self::default()
    }

    pub fn info(&self) -> Option<ShmBufferInfo> {
        let content = self.content.as_ref()?;
        Some(ShmBufferInfo {
            width: content.geometry.width(),
            height: content.geometry.height(),
            stride: content.geometry.stride(),
            format: content.format,
        })
    }

    /// Copies the buffer's pixels. `None` when the buffer was refused.
    pub fn read_pixels(&self) -> Option<Result<ShmPixels, ShmReadError>> {
        let content = self.content.as_ref()?;
        let geometry = content.geometry;
        let length = geometry.byte_len(content.format);
        let mut data = vec![0_u8; usize::try_from(length).ok()?];
        let read = content
            .slot
            .pool()
            .storage()
            .read_exact_at(geometry.offset(), &mut data)
            .map_err(ShmReadError::from);
        Some(read.map(|()| ShmPixels {
            width: geometry.width(),
            height: geometry.height(),
            stride: geometry.stride(),
            format: content.format,
            data,
        }))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/shm_buffer_tests.rs"]
mod tests;
