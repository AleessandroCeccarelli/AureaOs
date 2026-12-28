// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! A frame copied out of a client buffer for the renderer.

use super::{format::ShmFormat, storage::StorageError};

/// Why a buffer could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShmReadError {
    /// The client shrank its pool file after sharing it. The compositor
    /// should treat the client as broken rather than draw stale data.
    Truncated,
    Io,
}

impl From<StorageError> for ShmReadError {
    fn from(error: StorageError) -> Self {
        match error {
            StorageError::Truncated | StorageError::TooSmall => Self::Truncated,
            StorageError::NotRegularFile | StorageError::Io => Self::Io,
        }
    }
}

/// One copied frame. Rows are `stride` bytes apart; the last row holds only
/// its own pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShmPixels {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub format: ShmFormat,
    pub data: Vec<u8>,
}

impl ShmPixels {
    /// The bytes of row `y`, or `None` past the last row.
    pub fn row(&self, y: u32) -> Option<&[u8]> {
        if y >= self.height {
            return None;
        }
        let start = y as usize * self.stride as usize;
        let len = self.width as usize * self.format.bytes_per_pixel() as usize;
        self.data.get(start..start + len)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/shm_pixels_tests.rs"]
mod tests;
