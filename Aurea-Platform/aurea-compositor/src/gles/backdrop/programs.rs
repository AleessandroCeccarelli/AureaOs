// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Compilation and lifetime grouping for the separable backdrop material programs.

use smithay::backend::renderer::gles::{
    GlesError, GlesRenderer, GlesTexProgram, UniformName, UniformType,
};

use super::shaders::{
    HORIZONTAL_BLUR_FRAGMENT_SHADER, SATURATION_FRAGMENT_SHADER, VERTICAL_BLUR_FRAGMENT_SHADER,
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
        let blur_uniforms = [UniformName::new("texel_step", UniformType::_2f)];
        let horizontal = renderer.compile_custom_texture_shader(
            HORIZONTAL_BLUR_FRAGMENT_SHADER,
            &blur_uniforms,
        )?;
        let vertical = renderer.compile_custom_texture_shader(
            VERTICAL_BLUR_FRAGMENT_SHADER,
            &blur_uniforms,
        )?;

        let saturation_uniforms = [UniformName::new("saturation", UniformType::_1f)];
        let saturation = renderer.compile_custom_texture_shader(
            SATURATION_FRAGMENT_SHADER,
            &saturation_uniforms,
        )?;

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
