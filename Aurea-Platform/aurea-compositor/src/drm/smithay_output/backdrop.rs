// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM-output adapter for the renderer-local backdrop capture manager.

use smithay::{
    backend::renderer::{
        Color32F,
        element::{
            Kind, RenderElement,
            texture::{TextureBuffer, TextureRenderElement},
        },
        gles::{GlesRenderer, GlesTexture},
    },
    utils::{Logical, Physical, Rectangle, Size, Transform},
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
    // Renderer-owned capability used by the Quick Settings Acrylic path;
    // other floating panels will adopt this shared output-local pipeline later.
    #[allow(dead_code)]
    pub fn set_backdrop_material(&mut self, material: BackdropMaterial) {
        self.backdrop_manager.set_material(material);
    }

    // Renderer-owned capability used by the Quick Settings Acrylic path;
    // other floating panels will adopt this shared output-local pipeline later.
    #[allow(dead_code)]
    pub fn backdrop_material(&self) -> BackdropMaterial {
        self.backdrop_manager.material()
    }

    /// Captures explicitly prepared background layers into the output-local
    /// sampleable texture. The caller must exclude the translucent surface
    /// itself and every foreground element to prevent recursive blur.
    ///
    /// The operation stays on the GLES owner thread and performs no CPU readback.
    // Renderer-owned capability used by the Quick Settings Acrylic path;
    // other floating panels will adopt this shared output-local pipeline later.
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

    /// Creates a panel-sized element sampling the matching crop of the
    /// processed half-resolution backdrop. The texture remains owned by the
    /// output manager; the TextureBuffer holds a renderer-local texture clone.
    pub(crate) fn processed_backdrop_element(
        &self,
        renderer: &GlesRenderer,
        location: (f64, f64),
        physical_size: (i32, i32),
        output_scale: f64,
        opacity: f32,
    ) -> Option<TextureRenderElement<GlesTexture>> {
        if physical_size.0 <= 0
            || physical_size.1 <= 0
            || !location.0.is_finite()
            || !location.1.is_finite()
            || !output_scale.is_finite()
            || output_scale <= 0.0
            || !opacity.is_finite()
        {
            return None;
        }
        let target = self.backdrop_manager.output_target()?;
        let spec = target.spec();
        let texture = TextureBuffer::from_texture(
            renderer,
            target.texture().clone(),
            1,
            Transform::Normal,
            None,
        );
        let source = Rectangle::<f64, Logical>::new(
            (location.0 / 2.0, location.1 / 2.0).into(),
            (
                f64::from(physical_size.0) / 2.0,
                f64::from(physical_size.1) / 2.0,
            )
                .into(),
        );
        let logical_size: Size<i32, Logical> = (
            (f64::from(physical_size.0) / output_scale).round().max(1.0) as i32,
            (f64::from(physical_size.1) / output_scale).round().max(1.0) as i32,
        )
            .into();
        let logical_location = (location.0 / output_scale, location.1 / output_scale);
        // Reject source rectangles that would sample beyond the downsampled
        // output; this also protects callers during output-scale transitions.
        if source.loc.x < 0.0
            || source.loc.y < 0.0
            || source.loc.x + source.size.w > f64::from(spec.width())
            || source.loc.y + source.size.h > f64::from(spec.height())
        {
            return None;
        }
        Some(TextureRenderElement::from_texture_buffer(
            logical_location,
            &texture,
            Some(opacity.clamp(0.0, 1.0)),
            Some(source),
            Some(logical_size),
            Kind::Unspecified,
        ))
    }

    /// Releases the output-local target and shader programs before renderer teardown.
    // Renderer-owned capability used by the Quick Settings Acrylic path;
    // other floating panels will adopt this shared output-local pipeline later.
    #[allow(dead_code)]
    pub fn clear_backdrop(&mut self) {
        self.backdrop_manager.clear();
    }
}
