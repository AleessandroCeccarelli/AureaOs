// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Compilation and lifetime grouping for the separable backdrop material programs.

use smithay::backend::renderer::gles::{
    GlesError, GlesRenderer, GlesTexProgram,
};

use super::shaders::{
    HORIZONTAL_BLUR_FRAGMENT_SHADER, SATURATION_FRAGMENT_SHADER, VERTICAL_BLUR_FRAGMENT_SHADER,
    horizontal_blur_uniforms, saturation_uniforms, vertical_blur_uniforms,
};

/// Independently compiled horizontal, vertical and saturation stages.
///
/// Programs are tied to the renderer's EGL context. Keep this value on the
/// same Calloop/render thread and drop it before retiring that renderer.
pub struct GlesBackdropPrograms {
    horizontal: GlesTexProgram,
    vertical: GlesTexProgram,
    saturation: GlesTexProgram,
}

impl GlesBackdropPrograms {
    /// Compiles all material stages during renderer/output initialization.
    /// This method must not be called from the frame loop.
    pub fn compile(renderer: &mut GlesRenderer) -> Result<Self, GlesError> {
        let horizontal_uniforms = horizontal_blur_uniforms();
        let horizontal = renderer
            .compile_custom_texture_shader(HORIZONTAL_BLUR_FRAGMENT_SHADER, &horizontal_uniforms)?;
        let vertical_uniforms = vertical_blur_uniforms();
        let vertical = renderer
            .compile_custom_texture_shader(VERTICAL_BLUR_FRAGMENT_SHADER, &vertical_uniforms)?;

        let saturation_parameters = saturation_uniforms();
        let saturation = renderer
            .compile_custom_texture_shader(SATURATION_FRAGMENT_SHADER, &saturation_parameters)?;

        Ok(Self {
            horizontal,
            vertical,
            saturation,
        })
    }

    pub fn horizontal(&self) -> &GlesTexProgram {
        &self.horizontal
    }

    pub fn vertical(&self) -> &GlesTexProgram {
        &self.vertical
    }

    pub fn saturation(&self) -> &GlesTexProgram {
        &self.saturation
    }
}
