// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Render an ordered scene into a sampleable backdrop texture without CPU readback.

use smithay::{
    backend::renderer::{
        Bind, Color32F, Frame, Renderer, element::RenderElement, gles::GlesRenderer,
    },
    utils::{Physical, Rectangle, Size, Transform},
};

use super::target::GlesBackdropTarget;
use smithay::backend::renderer::gles::{GlesTexProgram, Uniform};

/// Copies the supplied scene into a GPU texture using Smithay's normal element
/// drawing path. The caller must provide only layers that belong behind the
/// translucent surface being prepared; foreground panels must be excluded.
pub fn render_backdrop_elements<E>(
    renderer: &mut GlesRenderer,
    target: &mut GlesBackdropTarget,
    elements: &[E],
    output_size: Size<i32, Physical>,
    scale: f64,
    clear_color: Color32F,
) -> Result<(), String>
where
    E: RenderElement<GlesRenderer>,
{
    if output_size.w <= 0 || output_size.h <= 0 {
        return Err("backdrop output dimensions must be positive".to_owned());
    }
    let spec = target.spec();
    if u32::try_from(output_size.w).ok() != Some(spec.width())
        || u32::try_from(output_size.h).ok() != Some(spec.height())
    {
        return Err("backdrop target dimensions do not match output".to_owned());
    }

    let scale = smithay::utils::Scale::from(scale);
    let damage = Rectangle::from_size(output_size);
    let mut framebuffer = renderer
        .bind(target.texture_mut())
        .map_err(|error| format!("backdrop texture framebuffer bind failed: {error}"))?;
    let mut frame = renderer
        .render(&mut framebuffer, output_size, Transform::Normal)
        .map_err(|error| format!("backdrop frame creation failed: {error}"))?;
    frame
        .clear(clear_color, &[damage])
        .map_err(|error| format!("backdrop target clear failed: {error}"))?;

    // Smithay's DRM compositor receives front-to-back elements and draws them
    // in reverse order to preserve the same alpha-composition stack.
    for element in elements.iter().rev() {
        let source = element.src();
        let destination = element.geometry(scale);
        if let Some(mut clipped) = damage.intersection(destination) {
            clipped.loc -= destination.loc;
            element
                .draw(&mut frame, source, destination, &[clipped], &[])
                .map_err(|error| format!("backdrop scene element rendering failed: {error}"))?;
        }
    }

    let sync = frame
        .finish()
        .map_err(|error| format!("backdrop frame finish failed: {error}"))?;
    renderer
        .wait(&sync)
        .map_err(|error| format!("backdrop texture synchronization failed: {error}"))?;
    Ok(())
}

/// Renders one texture-processing pass into a distinct sampleable target.
///
/// Source and destination must be different allocations. This helper is the
/// common GPU-only path for downsampling, horizontal/vertical blur and color
/// adjustment. The caller owns pass ordering and must not feed a target back
/// into itself.
pub fn render_backdrop_texture_pass(
    renderer: &mut GlesRenderer,
    source: &GlesBackdropTarget,
    destination: &mut GlesBackdropTarget,
    program: Option<&GlesTexProgram>,
    uniforms: &[Uniform<'_>],
) -> Result<(), String> {
    let source_spec = source.spec();
    let destination_spec = destination.spec();
    if source.texture().tex_id() == destination.texture().tex_id() {
        return Err("backdrop pass cannot sample from its active render target".to_owned());
    }
    if source_spec.width() == 0
        || source_spec.height() == 0
        || destination_spec.width() == 0
        || destination_spec.height() == 0
    {
        return Err("backdrop pass dimensions must be positive".to_owned());
    }
    let output_size = Size::<i32, Physical>::from((
        i32::try_from(destination_spec.width())
            .map_err(|_| "backdrop destination width exceeds GLES bounds")?,
        i32::try_from(destination_spec.height())
            .map_err(|_| "backdrop destination height exceeds GLES bounds")?,
    ));
    let damage = Rectangle::from_size(output_size);
    let mut framebuffer = renderer
        .bind(destination.texture_mut())
        .map_err(|error| format!("backdrop pass framebuffer bind failed: {error}"))?;
    let mut frame = renderer
        .render(&mut framebuffer, output_size, Transform::Normal)
        .map_err(|error| format!("backdrop pass frame creation failed: {error}"))?;
    frame
        .clear(Color32F::new(0.0, 0.0, 0.0, 0.0), &[damage])
        .map_err(|error| format!("backdrop pass target clear failed: {error}"))?;
    frame
        .render_texture_from_to(
            source.texture(),
            Rectangle::from_size(Size::<i32, smithay::utils::Buffer>::from((
                i32::try_from(source_spec.width())
                    .map_err(|_| "backdrop source width exceeds GLES bounds")?,
                i32::try_from(source_spec.height())
                    .map_err(|_| "backdrop source height exceeds GLES bounds")?,
            )))
            .to_f64(),
            damage,
            &[damage],
            &[],
            Transform::Normal,
            1.0,
            program,
            uniforms,
        )
        .map_err(|error| format!("backdrop texture pass failed: {error}"))?;
    let sync = frame
        .finish()
        .map_err(|error| format!("backdrop pass frame finish failed: {error}"))?;
    renderer
        .wait(&sync)
        .map_err(|error| format!("backdrop pass synchronization failed: {error}"))?;
    Ok(())
}
