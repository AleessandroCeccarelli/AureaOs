// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! One renderer-local Smithay offscreen renderbuffer for capture.
//!
//! This type owns GPU storage only. Admission against the per-output budget
//! remains the responsibility of the pool before constructing a target.

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Offscreen,
            gles::{GlesRenderbuffer, GlesRenderer},
        },
    },
    utils::{Buffer, Size},
};

use super::capture_budget::{CaptureTargetBudgetError, CaptureTargetSpec};

/// Pixel format used for the initial GLES capture target.
///
/// Smithay 0.7.0 maps Abgr8888 to GLES RGBA8 storage and four-byte pixels.
pub const CAPTURE_TARGET_FORMAT: Fourcc = Fourcc::Abgr8888;
const CAPTURE_BYTES_PER_PIXEL: usize = 4;

/// A Smithay-managed offscreen renderbuffer tied to its creating GLES context.
///
/// Keep this object on the compositor renderer's owner thread. It must not be
/// sent to capture workers or retained beyond the lifetime of that renderer.
pub struct GlesCaptureTarget {
    spec: CaptureTargetSpec,
    renderbuffer: GlesRenderbuffer,
}

impl GlesCaptureTarget {
    /// Allocates one offscreen target after validating its geometry.
    ///
    /// The caller must reserve the target in its output budget before calling
    /// this constructor and roll that reservation back if allocation fails.
    pub fn new(
        renderer: &mut GlesRenderer,
        width: u32,
        height: u32,
    ) -> Result<Self, GlesCaptureTargetError> {
        let spec = CaptureTargetSpec::new(
            width,
            height,
            std::num::NonZeroUsize::new(CAPTURE_BYTES_PER_PIXEL)
                .expect("four-byte pixel size is non-zero"),
        )?;

        let width = i32::try_from(spec.width())
            .map_err(|_| GlesCaptureTargetError::DimensionsOutOfRange)?;
        let height = i32::try_from(spec.height())
            .map_err(|_| GlesCaptureTargetError::DimensionsOutOfRange)?;

        let renderbuffer = renderer
            .create_buffer(
                CAPTURE_TARGET_FORMAT,
                Size::<i32, Buffer>::from((width, height)),
            )
            .map_err(|error| GlesCaptureTargetError::Allocation(error.to_string()))?;

        Ok(Self { spec, renderbuffer })
    }

    pub const fn spec(&self) -> CaptureTargetSpec {
        self.spec
    }

    pub fn renderbuffer(&self) -> &GlesRenderbuffer {
        &self.renderbuffer
    }

    /// Mutable access required by Smithay's Bind<GlesRenderbuffer> API.
    /// The borrow keeps the target exclusively leased while its framebuffer
    /// is bound and rendered; callers must finish the frame before returning.
    pub fn renderbuffer_mut(&mut self) -> &mut GlesRenderbuffer {
        &mut self.renderbuffer
    }
}

/// Errors produced before or during offscreen renderbuffer allocation.
#[derive(Debug)]
pub enum GlesCaptureTargetError {
    Budget(CaptureTargetBudgetError),
    DimensionsOutOfRange,
    Allocation(String),
}

impl From<CaptureTargetBudgetError> for GlesCaptureTargetError {
    fn from(error: CaptureTargetBudgetError) -> Self {
        Self::Budget(error)
    }
}

impl std::fmt::Display for GlesCaptureTargetError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Budget(error) => write!(formatter, "capture target geometry rejected: {error:?}"),
            Self::DimensionsOutOfRange => {
                formatter.write_str("capture target dimensions exceed Smithay's signed size range")
            }
            Self::Allocation(error) => write!(
                formatter,
                "Smithay GLES offscreen allocation failed: {error}"
            ),
        }
    }
}

impl std::error::Error for GlesCaptureTargetError {}
