// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! A bounded physical raster size and its logical desktop rectangle.

use crate::scene::SceneRect;

use super::SoftwareRenderError;

const MAX_TARGET_DIMENSION: u32 = 16_384;
const MAX_TARGET_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderTarget {
    logical_bounds: SceneRect,
    pixel_width: u32,
    pixel_height: u32,
}

impl RenderTarget {
    pub fn new(
        logical_bounds: SceneRect,
        pixel_width: u32,
        pixel_height: u32,
    ) -> Result<Self, SoftwareRenderError> {
        if pixel_width == 0
            || pixel_height == 0
            || pixel_width > MAX_TARGET_DIMENSION
            || pixel_height > MAX_TARGET_DIMENSION
        {
            return Err(SoftwareRenderError::InvalidTarget);
        }
        let bytes = u64::from(pixel_width)
            .checked_mul(u64::from(pixel_height))
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or(SoftwareRenderError::TargetTooLarge)?;
        if bytes > MAX_TARGET_BYTES || usize::try_from(bytes).is_err() {
            return Err(SoftwareRenderError::TargetTooLarge);
        }
        Ok(Self {
            logical_bounds,
            pixel_width,
            pixel_height,
        })
    }

    pub const fn logical_bounds(self) -> SceneRect {
        self.logical_bounds
    }

    pub const fn pixel_width(self) -> u32 {
        self.pixel_width
    }

    pub const fn pixel_height(self) -> u32 {
        self.pixel_height
    }
}
