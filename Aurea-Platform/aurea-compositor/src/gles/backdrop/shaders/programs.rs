// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Compilation and lifetime grouping for the separable backdrop blur programs.

use smithay::backend::renderer::gles::{
    GlesError, GlesRenderer, GlesTexProgram, UniformName, UniformType,
};

use super::shaders::{
    HORIZONTAL_BLUR_FRAGMENT_SHADER, VERTICAL_BLUR_FRAGMENT_SHADER,
};

/// The two independently compiled stages of the separable Gaussian blur.
///
/// Programs are tied to the renderer's EGL context. Keep this value on the
/// same Calloop/render thread and drop it before retiring that renderer.
pub struct GlesBackdropBlurPrograms {
    horizontal: GlesTexProgram,
    vertical: GlesTexProgram,
}

impl GlesBackdropBlurPrograms {
    /// Compiles both shader stages against the supplied Smithay GLES context.
    ///
    /// The caller should invoke this during output/renderer initialization,
    /// not from the frame loop. A failed second stage drops the first program
    /// through Smithay's renderer-owned cleanup queue.
    pub fn compile(renderer: &mut GlesRenderer) -> Result<Self, GlesError> {
        let uniforms = [UniformName::new("texel_step", UniformType::_2f)];
        let horizontal = renderer.compile_custom_texture_shader(
            HORIZONTAL_BLUR_FRAGMENT_SHADER,
            &uniforms,
        )?;
        let vertical = renderer.compile_custom_texture_shader(
            VERTICAL_BLUR_FRAGMENT_SHADER,
            &uniforms,
        )?;

        Ok(Self { horizontal, vertical })
    }

    pub fn horizontal(&self) -> &GlesTexProgram {
        &self.horizontal
    }

    pub fn vertical(&self) -> &GlesTexProgram {
        &self.vertical
    }
}
