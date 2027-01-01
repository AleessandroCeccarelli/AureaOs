// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns software composition of one immutable scene into a bounded target.

use super::{
    RenderTarget, RenderedFrame, SoftwareRenderError, SoftwareSurface,
    rasterizer::rasterize_surface,
};
use crate::scene::MAX_SCENE_NODES;

#[derive(Clone, Copy, Debug, Default)]
pub struct SoftwareRendererManager;

impl SoftwareRendererManager {
    /// Composes owned SHM surfaces in scene-layer and stacking order.
    pub fn render(
        &self,
        target: RenderTarget,
        surfaces: &[SoftwareSurface],
    ) -> Result<RenderedFrame, SoftwareRenderError> {
        if surfaces.len() > MAX_SCENE_NODES {
            return Err(SoftwareRenderError::TooManySurfaces);
        }
        let pixel_count = usize::try_from(target.pixel_width())
            .ok()
            .and_then(|width| {
                usize::try_from(target.pixel_height())
                    .ok()
                    .and_then(|height| width.checked_mul(height))
            })
            .ok_or(SoftwareRenderError::TargetTooLarge)?;
        let byte_count = pixel_count
            .checked_mul(4)
            .ok_or(SoftwareRenderError::TargetTooLarge)?;
        let mut pixels = Vec::new();
        pixels
            .try_reserve_exact(byte_count)
            .map_err(|_| SoftwareRenderError::TargetAllocationFailed)?;
        pixels.resize(byte_count, 0);
        for pixel in pixels.chunks_exact_mut(4) {
            pixel[3] = 255;
        }

        let mut order = surfaces.iter().collect::<Vec<_>>();
        order.sort_by_key(|surface| (surface.node().layer(), surface.node().stacking_order()));
        for surface in order {
            if surface.node().opacity() == crate::scene::SceneOpacity::TRANSPARENT {
                continue;
            }
            rasterize_surface(target, surface, &mut pixels)?;
        }
        Ok(RenderedFrame::new(target, pixels))
    }
}
