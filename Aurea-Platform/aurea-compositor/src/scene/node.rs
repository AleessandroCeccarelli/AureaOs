// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! One renderer-neutral surface placement in a scene snapshot.

use aurea_wayland::{
    SurfaceBufferOffset, SurfaceBufferScale, SurfaceBufferTransform, WaylandSurfaceId,
};
use aurea_windowing::WindowId;

use super::{SceneLayer, SceneOpacity, SceneRect};

/// A committed surface placement. It does not retain or lease the surface buffer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneNode {
    surface: WaylandSurfaceId,
    window: Option<WindowId>,
    commit_generation: u64,
    buffer_offset: SurfaceBufferOffset,
    buffer_scale: SurfaceBufferScale,
    buffer_transform: SurfaceBufferTransform,
    bounds: SceneRect,
    clip: Option<SceneRect>,
    layer: SceneLayer,
    stacking_order: u64,
    opacity: SceneOpacity,
}

impl SceneNode {
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        surface: WaylandSurfaceId,
        window: Option<WindowId>,
        commit_generation: u64,
        buffer_offset: SurfaceBufferOffset,
        buffer_scale: SurfaceBufferScale,
        buffer_transform: SurfaceBufferTransform,
        bounds: SceneRect,
        clip: Option<SceneRect>,
        layer: SceneLayer,
        stacking_order: u64,
        opacity: SceneOpacity,
    ) -> Self {
        Self {
            surface,
            window,
            commit_generation,
            buffer_offset,
            buffer_scale,
            buffer_transform,
            bounds,
            clip,
            layer,
            stacking_order,
            opacity,
        }
    }

    pub fn surface(&self) -> &WaylandSurfaceId {
        &self.surface
    }

    pub const fn window(&self) -> Option<WindowId> {
        self.window
    }

    pub const fn commit_generation(&self) -> u64 {
        self.commit_generation
    }

    pub const fn buffer_offset(&self) -> SurfaceBufferOffset {
        self.buffer_offset
    }

    pub const fn buffer_scale(&self) -> SurfaceBufferScale {
        self.buffer_scale
    }

    pub const fn buffer_transform(&self) -> SurfaceBufferTransform {
        self.buffer_transform
    }

    pub const fn bounds(&self) -> SceneRect {
        self.bounds
    }

    pub const fn clip(&self) -> Option<SceneRect> {
        self.clip
    }

    pub const fn layer(&self) -> SceneLayer {
        self.layer
    }

    pub const fn stacking_order(&self) -> u64 {
        self.stacking_order
    }

    pub const fn opacity(&self) -> SceneOpacity {
        self.opacity
    }
}
