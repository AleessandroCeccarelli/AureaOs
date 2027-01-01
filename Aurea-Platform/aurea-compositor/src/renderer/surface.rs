// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! One immutable scene node paired with an owned SHM pixel copy.

use aurea_wayland::ShmPixels;

use crate::{scene::SceneNode, service::renderer_input::RendererSurfaceFrame};

use super::SoftwareRenderError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoftwareSurface {
    node: SceneNode,
    pixels: ShmPixels,
}

impl SoftwareSurface {
    pub fn new(node: SceneNode, pixels: ShmPixels) -> Result<Self, SoftwareRenderError> {
        let row_bytes = usize::try_from(pixels.width)
            .ok()
            .and_then(|width| width.checked_mul(pixels.format.bytes_per_pixel() as usize))
            .ok_or(SoftwareRenderError::InvalidSurfacePixels)?;
        let stride = usize::try_from(pixels.stride)
            .map_err(|_| SoftwareRenderError::InvalidSurfacePixels)?;
        let required = usize::try_from(pixels.height.saturating_sub(1))
            .ok()
            .and_then(|rows| rows.checked_mul(stride))
            .and_then(|prefix| prefix.checked_add(row_bytes))
            .ok_or(SoftwareRenderError::InvalidSurfacePixels)?;
        if pixels.width == 0
            || pixels.height == 0
            || stride < row_bytes
            || pixels.data.len() < required
        {
            return Err(SoftwareRenderError::InvalidSurfacePixels);
        }
        Ok(Self { node, pixels })
    }

    pub fn copy_from(frame: &RendererSurfaceFrame) -> Result<Self, SoftwareRenderError> {
        Self::new(frame.node().clone(), frame.copy_shm_pixels()?)
    }

    pub fn node(&self) -> &SceneNode {
        &self.node
    }

    pub fn pixels(&self) -> &ShmPixels {
        &self.pixels
    }
}
