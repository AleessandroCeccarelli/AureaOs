// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded lifecycle and capture coordination for one output's backdrop texture.

use std::num::NonZeroUsize;

use smithay::{
    backend::renderer::{
        Color32F,
        element::RenderElement,
        gles::{GlesRenderer, Uniform},
    },
    utils::{Physical, Size},
};

use super::{
    capture::{render_backdrop_elements, render_backdrop_texture_pass},
    material::BackdropMaterial,
    programs::GlesBackdropPrograms,
    target::{GlesBackdropTarget, GlesBackdropTargetError},
};
use crate::gles::capture_budget::{CaptureTargetBudget, CaptureTargetSpec};

const BYTES_PER_PIXEL: usize = 4;

/// Owns the reusable backdrop target, material policy and shader programs.
///
/// All GPU resources stay on the renderer thread and are released before its
/// EGL context is retired. Material policy is independent of GPU resource lifetime.
pub struct GlesBackdropManager {
    budget: CaptureTargetBudget,
    capture_target: Option<GlesBackdropTarget>,
    downsample_target: Option<GlesBackdropTarget>,
    horizontal_target: Option<GlesBackdropTarget>,
    output_target: Option<GlesBackdropTarget>,
    output_valid: bool,
    programs: Option<GlesBackdropPrograms>,
    programs_initialization_attempted: bool,
    material: BackdropMaterial,
    allocated_bytes: usize,
}

impl Default for GlesBackdropManager {
    fn default() -> Self {
        Self::new(CaptureTargetBudget::new(
            NonZeroUsize::new(4).expect("four targets are non-zero"),
            NonZeroUsize::new(64 * 1024 * 1024).expect("backdrop budget is non-zero"),
        ))
    }
}

impl GlesBackdropManager {
    pub const fn new(budget: CaptureTargetBudget) -> Self {
        Self {
            budget,
            capture_target: None,
            downsample_target: None,
            horizontal_target: None,
            output_target: None,
            output_valid: false,
            programs: None,
            programs_initialization_attempted: false,
            material: BackdropMaterial::acrylic(),
            allocated_bytes: 0,
        }
    }

    /// Compiles and retains the material shaders once for this output.
    ///
    /// Call during renderer initialization or before enabling translucent UI,
    /// never on every frame. Repeated calls are inexpensive no-ops.
    pub fn initialize_programs(
        &mut self,
        renderer: &mut GlesRenderer,
    ) -> Result<(), smithay::backend::renderer::gles::GlesError> {
        if self.programs_initialization_attempted {
            return Ok(());
        }
        // Mark initialization complete only after every shader stage has
        // compiled successfully. A transient context/resource failure must
        // remain retryable on the next renderer-owned initialization attempt.
        let programs = GlesBackdropPrograms::compile(renderer)?;
        self.programs = Some(programs);
        self.programs_initialization_attempted = true;
        Ok(())
    }

    pub fn programs(&self) -> Option<&GlesBackdropPrograms> {
        self.programs.as_ref()
    }

    /// Changes the appearance without reallocating the output's GPU resources.
    pub fn set_material(&mut self, material: BackdropMaterial) {
        self.material = material;
    }

    pub const fn material(&self) -> BackdropMaterial {
        self.material
    }

    /// Ensures a four-target pipeline: full-resolution capture plus three
    /// half-resolution processing targets. Allocation is admitted as one
    /// bounded set before any new GPU resource is retained.
    fn ensure_targets(
        &mut self,
        renderer: &mut GlesRenderer,
        width: u32,
        height: u32,
    ) -> Result<(), GlesBackdropTargetError> {
        let half_width = width.div_ceil(2).max(1);
        let half_height = height.div_ceil(2).max(1);
        let full_spec = CaptureTargetSpec::new(
            width,
            height,
            NonZeroUsize::new(BYTES_PER_PIXEL).expect("RGBA pixel size is non-zero"),
        )?;
        let half_spec = CaptureTargetSpec::new(
            half_width,
            half_height,
            NonZeroUsize::new(BYTES_PER_PIXEL).expect("RGBA pixel size is non-zero"),
        )?;
        let matches = self
            .capture_target
            .as_ref()
            .is_some_and(|target| target.spec() == full_spec)
            && self
                .downsample_target
                .as_ref()
                .is_some_and(|target| target.spec() == half_spec)
            && self
                .horizontal_target
                .as_ref()
                .is_some_and(|target| target.spec() == half_spec)
            && self
                .output_target
                .as_ref()
                .is_some_and(|target| target.spec() == half_spec);
        if matches {
            return Ok(());
        }

        let total_bytes = full_spec
            .allocation_bytes()
            .checked_add(
                half_spec
                    .allocation_bytes()
                    .checked_mul(3)
                    .ok_or(crate::gles::capture_budget::CaptureTargetBudgetError::SizeOverflow)?,
            )
            .ok_or(crate::gles::capture_budget::CaptureTargetBudgetError::SizeOverflow)?;
        if total_bytes > self.budget.max_bytes() {
            return Err(
                crate::gles::capture_budget::CaptureTargetBudgetError::ByteLimitReached.into(),
            );
        }
        self.budget.permits(0, 0, full_spec)?;
        self.budget
            .permits(1, full_spec.allocation_bytes(), half_spec)?;
        self.budget.permits(
            2,
            full_spec.allocation_bytes() + half_spec.allocation_bytes(),
            half_spec,
        )?;
        self.budget.permits(
            3,
            full_spec.allocation_bytes() + half_spec.allocation_bytes() * 2,
            half_spec,
        )?;

        // Retire the old geometry only after the replacement has passed every
        // budget check. Keeping both complete sets alive during allocation
        // would temporarily exceed the per-output memory ceiling on resize.
        // If allocation now fails, the caller uses its opaque panel fallback.
        self.capture_target = None;
        self.downsample_target = None;
        self.horizontal_target = None;
        self.output_target = None;
        self.output_valid = false;
        self.allocated_bytes = 0;

        let capture = GlesBackdropTarget::new(renderer, width, height)?;
        let downsample = GlesBackdropTarget::new(renderer, half_width, half_height)?;
        let horizontal = GlesBackdropTarget::new(renderer, half_width, half_height)?;
        let output = GlesBackdropTarget::new(renderer, half_width, half_height)?;
        self.capture_target = Some(capture);
        self.downsample_target = Some(downsample);
        self.horizontal_target = Some(horizontal);
        self.output_target = Some(output);
        self.allocated_bytes = total_bytes;
        Ok(())
    }

    /// Captures caller-selected background layers. The caller must exclude
    /// every foreground panel and application layer that must remain sharp.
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
        if width == 0 || height == 0 {
            return Err(GlesBackdropTargetError::DimensionsOutOfRange);
        }
        // Invalidate only the processed image, not its reusable allocation.
        // Clearing the target here would force all four GPU textures to be
        // reallocated on every frame and defeat the bounded output cache.
        self.output_valid = false;
        self.ensure_targets(renderer, width, height)?;
        let target = self.capture_target.as_mut().expect("pipeline allocated");
        render_backdrop_elements(renderer, target, elements, output_size, scale, clear_color)
            .map_err(GlesBackdropTargetError::Allocation)?;
        Ok(self
            .capture_target
            .as_ref()
            .expect("pipeline remains allocated"))
    }

    /// Executes downsample -> horizontal blur -> vertical blur on the GPU.
    /// The returned texture is half-resolution and remains owned by this manager.
    pub fn process_masked(
        &mut self,
        renderer: &mut GlesRenderer,
        panel_bounds: (f32, f32, f32, f32),
        corner_radius_px: f32,
    ) -> Result<&GlesBackdropTarget, GlesBackdropTargetError> {
        self.output_valid = false;
        let programs = self.programs.as_ref().ok_or_else(|| {
            GlesBackdropTargetError::Allocation("backdrop shaders are not initialized".to_owned())
        })?;
        let capture = self.capture_target.as_ref().ok_or_else(|| {
            GlesBackdropTargetError::Allocation("backdrop scene has not been captured".to_owned())
        })?;
        render_backdrop_texture_pass(
            renderer,
            capture,
            self.downsample_target.as_mut().expect("pipeline allocated"),
            None,
            &[],
        )
        .map_err(GlesBackdropTargetError::Allocation)?;

        let downsample = self.downsample_target.as_ref().expect("pipeline allocated");
        let material = self.material;
        let blur_scale = material.blur_radius_px() / 6.0;
        let half_step = (
            blur_scale / downsample.spec().width() as f32,
            blur_scale / downsample.spec().height() as f32,
        );
        let horizontal_uniforms = [Uniform::new("texel_step", half_step)];
        render_backdrop_texture_pass(
            renderer,
            downsample,
            self.horizontal_target.as_mut().expect("pipeline allocated"),
            Some(programs.horizontal()),
            &horizontal_uniforms,
        )
        .map_err(GlesBackdropTargetError::Allocation)?;

        let horizontal = self.horizontal_target.as_ref().expect("pipeline allocated");
        let capture_spec = capture.spec();
        let width = capture_spec.width() as f32;
        let height = capture_spec.height() as f32;
        let (x, y, panel_width, panel_height) = panel_bounds;
        if ![x, y, panel_width, panel_height, corner_radius_px]
            .into_iter()
            .all(f32::is_finite)
            || panel_width <= 0.0
            || panel_height <= 0.0
            || corner_radius_px < 0.0
            || x < 0.0
            || y < 0.0
            || x + panel_width > width
            || y + panel_height > height
        {
            return Err(GlesBackdropTargetError::DimensionsOutOfRange);
        }
        let vertical_uniforms = [
            Uniform::new("texel_step", half_step),
            Uniform::new("saturation", material.saturation()),
            Uniform::new("tint", material.tint_rgba()),
            Uniform::new("opacity", material.opacity()),
            Uniform::new(
                "panel_rect",
                [
                    x / width.min(height),
                    y / width.min(height),
                    panel_width / width.min(height),
                    panel_height / width.min(height),
                ],
            ),
            Uniform::new("corner_radius", corner_radius_px / width.min(height)),
            Uniform::new(
                "output_aspect",
                [width / width.min(height), height / width.min(height)],
            ),
            Uniform::new("mask_edge_softness", 1.0 / width.min(height)),
        ];
        render_backdrop_texture_pass(
            renderer,
            horizontal,
            self.output_target.as_mut().expect("pipeline allocated"),
            Some(programs.vertical()),
            &vertical_uniforms,
        )
        .map_err(GlesBackdropTargetError::Allocation)?;

        self.output_valid = true;
        Ok(self.output_target.as_ref().expect("pipeline allocated"))
    }

    /// Borrows the processed half-resolution texture for compositor composition.
    /// The returned target remains owned by this manager and is valid until the
    /// next processing pass or target reallocation.
    pub fn output_target(&self) -> Option<&GlesBackdropTarget> {
        self.output_valid.then_some(())?;
        self.output_target.as_ref()
    }

    /// Drops renderer-local GPU storage. The visual material policy is retained.
    pub fn clear(&mut self) {
        self.capture_target = None;
        self.downsample_target = None;
        self.horizontal_target = None;
        self.output_target = None;
        self.output_valid = false;
        self.programs = None;
        self.programs_initialization_attempted = false;
        self.allocated_bytes = 0;
    }

    pub const fn allocated_bytes(&self) -> usize {
        self.allocated_bytes
    }

    pub const fn budget(&self) -> CaptureTargetBudget {
        self.budget
    }
}
