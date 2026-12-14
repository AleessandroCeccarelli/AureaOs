// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Sampleable offscreen texture used to retain the scene behind translucent UI.

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Offscreen,
            gles::{GlesRenderer, GlesTexture},
        },
    },
    utils::{Buffer, Size},
};

use super::super::capture_budget::{CaptureTargetBudgetError, CaptureTargetSpec};

pub const BACKDROP_TARGET_FORMAT: Fourcc = Fourcc::Abgr8888;
const BYTES_PER_PIXEL: usize = 4;

/// A renderer-owned texture target. Unlike the screenshot renderbuffer, this
/// storage remains a GLES texture and can be sampled by a later shader pass.
pub struct GlesBackdropTarget {
    spec: CaptureTargetSpec,
    texture: GlesTexture,
}

impl GlesBackdropTarget {
    pub fn new(
        renderer: &mut GlesRenderer,
        width: u32,
        height: u32,
    ) -> Result<Self, GlesBackdropTargetError> {
        let spec = CaptureTargetSpec::new(
            width,
            height,
            std::num::NonZeroUsize::new(BYTES_PER_PIXEL).expect("RGBA pixel size is non-zero"),
        )?;
        let width = i32::try_from(spec.width())
            .map_err(|_| GlesBackdropTargetError::DimensionsOutOfRange)?;
        let height = i32::try_from(spec.height())
            .map_err(|_| GlesBackdropTargetError::DimensionsOutOfRange)?;
        let texture = renderer
            .create_buffer(
                BACKDROP_TARGET_FORMAT,
                Size::<i32, Buffer>::from((width, height)),
            )
            .map_err(|error| GlesBackdropTargetError::Allocation(error.to_string()))?;
        Ok(Self { spec, texture })
    }

    pub const fn spec(&self) -> CaptureTargetSpec {
        self.spec
    }

    pub fn texture(&self) -> &GlesTexture {
        &self.texture
    }

    pub fn texture_mut(&mut self) -> &mut GlesTexture {
        &mut self.texture
    }
}

#[derive(Debug)]
pub enum GlesBackdropTargetError {
    Budget(CaptureTargetBudgetError),
    DimensionsOutOfRange,
    Allocation(String),
}

impl From<CaptureTargetBudgetError> for GlesBackdropTargetError {
    fn from(error: CaptureTargetBudgetError) -> Self {
        Self::Budget(error)
    }
}

impl std::fmt::Display for GlesBackdropTargetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Budget(error) => {
                write!(f, "backdrop target budget rejected allocation: {error:?}")
            }
            Self::DimensionsOutOfRange => {
                f.write_str("backdrop target dimensions exceed GLES bounds")
            }
            Self::Allocation(error) => write!(f, "backdrop texture allocation failed: {error}"),
        }
    }
}

impl std::error::Error for GlesBackdropTargetError {}
