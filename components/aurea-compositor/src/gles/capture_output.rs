// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-output owner for the bounded offscreen capture target.

use aurea_desktop_api::application::{CaptureFrame, CaptureTimestamp};

use smithay::{
    backend::renderer::{
        gles::GlesRenderer,
        Color32F,
    },
    utils::{Physical, Size},
};

use super::{
    capture_budget::CaptureTargetBudget,
    capture_readback::{readback_capture_target, GlesCapturePixels},
    capture_render::render_elements_into_capture_target,
    capture_target::GlesCaptureTargetError,
    capture_target_pool::{CaptureTargetId, GlesCaptureTargetPool},
};

/// Owns the offscreen target pool associated with one physical output.
///
/// This adapter is intentionally explicit: constructing it does not start
/// capture, and rendering occurs only when the authorized session owner calls
/// `render`. It remains on the same Calloop thread as its GLES renderer.
pub struct GlesCaptureOutput {
    targets: GlesCaptureTargetPool,
}

impl GlesCaptureOutput {
    /// Creates an output-local capture target pool with fixed memory limits.
    pub fn new(budget: CaptureTargetBudget) -> Self {
        Self {
            targets: GlesCaptureTargetPool::new(budget),
        }
    }

    /// Renders the shared, ordered output scene into this output's target.
    ///
    /// The caller must invoke this only while a capture session is authorized.
    /// The operation is synchronous with respect to Smithay's render sync point;
    /// it is not a recording-grade asynchronous readback implementation.
    pub fn render<E>(
        &mut self,
        renderer: &mut GlesRenderer,
        elements: &[E],
        output_size: Size<i32, Physical>,
        scale: f64,
        clear_color: Color32F,
    ) -> Result<CaptureTargetId, GlesCaptureTargetError>
    where
        E: smithay::backend::renderer::element::RenderElement<GlesRenderer>,
    {
        let target_id = self
            .targets
            .get_or_create(
                renderer,
                u32::try_from(output_size.w).map_err(|_| {
                    GlesCaptureTargetError::DimensionsOutOfRange
                })?,
                u32::try_from(output_size.h).map_err(|_| {
                    GlesCaptureTargetError::DimensionsOutOfRange
                })?,
            )?;

        let target = self
            .targets
            .get_mut(target_id)
            .ok_or_else(|| {
                GlesCaptureTargetError::Allocation(
                    "capture target pool returned an invalid target identifier".to_owned(),
                )
            })?;

        render_elements_into_capture_target(
            renderer,
            target,
            elements,
            output_size,
            scale,
            clear_color,
        )
        .map_err(GlesCaptureTargetError::Allocation)?;

        Ok(target_id)
    }

    /// Reads the previously rendered target into owned CPU pixels.
    ///
    /// This operation may block while the GLES pixel-pack buffer is mapped.
    /// It is intended for explicitly requested screenshots and correctness
    /// experiments, not continuous recording.
    pub fn readback(
        &mut self,
        renderer: &mut GlesRenderer,
        target_id: CaptureTargetId,
    ) -> Result<GlesCapturePixels, String> {
        let target = self
            .targets
            .get_mut(target_id)
            .ok_or_else(|| "capture target identifier is not owned by this output".to_owned())?;
        readback_capture_target(renderer, target)
    }

    /// Reads the target and constructs a validated technology-independent frame.
    pub fn readback_frame(
        &mut self,
        renderer: &mut GlesRenderer,
        target_id: CaptureTargetId,
        timestamp: CaptureTimestamp,
    ) -> Result<CaptureFrame, String> {
        self.readback(renderer, target_id)?.into_capture_frame(timestamp)
    }

    /// Performs one explicitly requested screenshot-style capture operation.
    ///
    /// This convenience path renders the supplied scene and immediately copies
    /// the result into an owned CPU frame. The caller is responsible for checking
    /// the active session's authorization before calling it and for submitting
    /// the returned frame to that session's bounded inbox. Since Smithay's
    /// mapping may block, this method must not be scheduled as a continuous
    /// recording frame callback.
    pub fn capture_frame<E>(
        &mut self,
        renderer: &mut GlesRenderer,
        elements: &[E],
        output_size: Size<i32, Physical>,
        scale: f64,
        clear_color: Color32F,
        timestamp: CaptureTimestamp,
    ) -> Result<CaptureFrame, String>
    where
        E: smithay::backend::renderer::element::RenderElement<GlesRenderer>,
    {
        let target_id = self
            .render(renderer, elements, output_size, scale, clear_color)
            .map_err(|error| format!("GLES capture scene rendering failed: {error}"))?;
        self.readback_frame(renderer, target_id, timestamp)
    }

    /// Reports the number of GPU targets retained for this output.
    pub fn allocated_targets(&self) -> usize {
        self.targets.allocated_targets()
    }

    /// Reports the conservative GPU allocation estimate for this output.
    pub const fn allocated_bytes(&self) -> usize {
        self.targets.allocated_bytes()
    }
}
