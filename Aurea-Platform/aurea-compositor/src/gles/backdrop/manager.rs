// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded lifecycle and capture coordination for one output's backdrop texture.

use std::num::NonZeroUsize;

use smithay::{
    backend::renderer::{Color32F, element::RenderElement, gles::GlesRenderer},
    utils::{Physical, Size},
};

use super::{
    capture::render_backdrop_elements,
    target::{GlesBackdropTarget, GlesBackdropTargetError},
};
use crate::gles::capture_budget::{CaptureTargetBudget, CaptureTargetSpec};

const BYTES_PER_PIXEL: usize = 4;

/// Owns one reusable full-output backdrop texture on the renderer thread.
/// A single target bounds memory and avoids retaining stale output resolutions.
pub struct GlesBackdropManager {
    budget: CaptureTargetBudget,
    target: Option<GlesBackdropTarget>,
    allocated_bytes: usize,
}

impl Default for GlesBackdropManager {
    fn default() -> Self {
        Self::new(CaptureTargetBudget::new(
            NonZeroUsize::new(1).expect("one target is non-zero"),
            NonZeroUsize::new(64 * 1024 * 1024).expect("backdrop budget is non-zero"),
        ))
    }
}

impl GlesBackdropManager {
    pub const fn new(budget: CaptureTargetBudget) -> Self {
        Self { budget, target: None, allocated_bytes: 0 }
    }

    /// Captures only the caller-supplied background layers into GPU texture
    /// storage. No pixel-pack mapping or CPU readback is performed.
    pub fn capture<E>(
        &mut self,
        renderer: &mut GlesRenderer,
        elements: &[E],
        output_size: Size<i32, Physical>,
        scale: f64,
        clear_color: Color32F,
    ) -> Result<&GlesBackdropTarget, GlesBackdropTargetError>
    where
        E: RenderElement<GlesRenderer>,
    {
        let width = u32::try_from(output_size.w)
            .map_err(|_| GlesBackdropTargetError::DimensionsOutOfRange)?;
        let height = u32::try_from(output_size.h)
            .map_err(|_| GlesBackdropTargetError::DimensionsOutOfRange)?;
        let spec = CaptureTargetSpec::new(
            width, height,
            NonZeroUsize::new(BYTES_PER_PIXEL).expect("RGBA pixel size is non-zero"),
        )?;

        if self.target.as_ref().is_none_or(|target| target.spec() != spec) {
            self.target = None;
            self.allocated_bytes = 0;
            self.budget.permits(0, 0, spec)?;
            let target = GlesBackdropTarget::new(renderer, width, height)?;
            self.allocated_bytes = spec.allocation_bytes();
            self.target = Some(target);
        }

        let target = self.target.as_mut().expect("target allocated above");
        render_backdrop_elements(renderer, target, elements, output_size, scale, clear_color)
            .map_err(GlesBackdropTargetError::Allocation)?;
        Ok(self.target.as_ref().expect("target remains allocated"))
    }

    /// Drops renderer-local GPU storage. Call before the owning GLES renderer is retired.
    pub fn clear(&mut self) {
        self.target = None;
        self.allocated_bytes = 0;
    }

    pub const fn allocated_bytes(&self) -> usize { self.allocated_bytes }

    pub const fn budget(&self) -> CaptureTargetBudget { self.budget }
}
