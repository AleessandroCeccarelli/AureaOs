// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Validation and source errors for software scene composition.

use super::super::service::renderer_input::{RendererInputError, RendererSurfaceReadError};
use crate::scene::SceneError;
use aurea_wayland::BufferUseLeaseError;

#[derive(Debug)]
pub enum SoftwareRenderError {
    InvalidTarget,
    TargetTooLarge,
    TargetAllocationFailed,
    TooManySurfaces,
    InvalidSurfacePixels,
    SurfaceOffsetOverflow,
    SurfaceRead(RendererSurfaceReadError),
    Scene(SceneError),
    SceneCapture(RendererInputError),
    LeaseCompletion(BufferUseLeaseError),
}

impl From<RendererInputError> for SoftwareRenderError {
    fn from(error: RendererInputError) -> Self {
        Self::SceneCapture(error)
    }
}

impl From<SceneError> for SoftwareRenderError {
    fn from(error: SceneError) -> Self {
        Self::Scene(error)
    }
}

impl From<RendererSurfaceReadError> for SoftwareRenderError {
    fn from(error: RendererSurfaceReadError) -> Self {
        Self::SurfaceRead(error)
    }
}
