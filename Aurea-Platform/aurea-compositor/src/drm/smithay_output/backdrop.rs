// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM-output adapter for the renderer-local backdrop capture manager.

use smithay::{
    backend::renderer::{Color32F, element::RenderElement, gles::GlesRenderer},
    utils::{Physical, Size},
};

use crate::gles::backdrop::{BackdropMaterial, GlesBackdropTargetError};

use super::SmithayDrmOutput;

impl SmithayDrmOutput {
    /// Compiles and caches the output's Acrylic shader programs.
    ///
    /// Call once after the GLES renderer is created and before showing glass UI.
    pub fn initialize_backdrop_materials(
        &mut self,
        renderer: &mut GlesRenderer,
    ) -> Result<(), smithay::backend::renderer::gles::GlesError> {
        self.backdrop_manager.initialize_programs(renderer)
    }

    /// Changes the output's default translucent-surface material without
    /// recreating the target or recompiling shader programs.
    // Public output capability retained for the translucent-surface pipeline;
    // current scene composition has not connected its consumer yet.
    #[allow(dead_code)]
    pub fn set_backdrop_material(&mut self, material: BackdropMaterial) {
        self.backdrop_manager.set_material(material);
    }

    // Public output capability retained for the translucent-surface pipeline;
    // current scene composition has not connected its consumer yet.
    #[allow(dead_code)]
    pub fn backdrop_material(&self) -> BackdropMaterial {
        self.backdrop_manager.material()
    }

    /// Captures explicitly prepared background layers into the output-local
    /// sampleable texture. The caller must exclude the translucent surface
    /// itself and every foreground element to prevent recursive blur.
    ///
    /// The operation stays on the GLES owner thread and performs no CPU readback.
    // Public output capability retained for the translucent-surface pipeline;
    // current scene composition has not connected its consumer yet.
    #[allow(dead_code)]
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
            .capture(
                renderer,
                background_elements,
                output_size,
                scale,
                clear_color,
            )
            .map(|_| ())
    }

    /// Releases the output-local target and shader programs before renderer teardown.
    // Public output capability retained for the translucent-surface pipeline;
    // current scene composition has not connected its consumer yet.
    #[allow(dead_code)]
    pub fn clear_backdrop(&mut self) {
        self.backdrop_manager.clear();
    }
}
