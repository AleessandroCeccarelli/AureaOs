// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM-output adapter for the renderer-local backdrop capture manager.

use smithay::{
    backend::renderer::{Color32F, element::RenderElement, gles::GlesRenderer},
    utils::{Physical, Size},
};

use crate::gles::backdrop::GlesBackdropTargetError;

use super::SmithayDrmOutput;

impl SmithayDrmOutput {\n    /// Compiles and caches the output's Acrylic shader programs.\n    /// Call once after the GLES renderer is created and before showing glass UI.\n    pub fn initialize_backdrop_materials(\n        &mut self,\n        renderer: &mut GlesRenderer,\n    ) -> Result<(), smithay::backend::renderer::gles::GlesError> {\n        self.backdrop_manager.initialize_programs(renderer)\n    }\n
    /// Captures an explicitly prepared set of background layers into the
    /// output-local sampleable texture. The caller must exclude the translucent
    /// surface itself and every foreground element to prevent recursive blur.
    ///
    /// The operation stays on the GLES owner thread and performs no CPU readback.
    pub fn capture_backdrop<E>(
        &mut self,
        renderer: &mut GlesRenderer,
        background_elements: &[E],
        output_size: Size<i32, Physical>,
        scale: f64,
        clear_color: Color32F,
    ) -> Result<(), GlesBackdropTargetError>
    where
        E: RenderElement<GlesRenderer>,
    {
        self.backdrop_manager
            .capture(renderer, background_elements, output_size, scale, clear_color)
            .map(|_| ())
    }

    /// Retires the output-local backdrop texture at a safe renderer lifecycle boundary.
    pub fn clear_backdrop(&mut self) {
        self.backdrop_manager.clear();
    }
}
