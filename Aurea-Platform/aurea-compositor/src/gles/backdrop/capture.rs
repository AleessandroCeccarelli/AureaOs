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
