// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Render an already-prepared Smithay scene into an offscreen capture target.
//!
//! This module does not prepare scene elements, schedule capture, or read
//! pixels back to the CPU. The caller owns those lifecycle decisions.

use smithay::{
    backend::renderer::{
        element::{Element, RenderElement},
        gles::GlesRenderer,
        Bind, Color32F, Frame, Renderer,
    },
    utils::{Physical, Rectangle, Size, Transform},
};

use super::capture_target::GlesCaptureTarget;

/// Renders the supplied ordered scene elements into one leased capture target.
///
/// The elements must be the same front-to-back list prepared for the physical
/// output. The target must match output_size; no implicit scaling or
/// resampling is performed. This function waits for Smithay frame sync before
/// releasing the framebuffer borrow, so the target is not returned while its
/// render commands are still outstanding.
pub fn render_elements_into_capture_target<E>(
    renderer: &mut GlesRenderer,
    target: &mut GlesCaptureTarget,
    elements: &[E],
    output_size: Size<i32, Physical>,
    scale: f64,
    clear_color: Color32F,
) -> Result<(), String>
where
    E: RenderElement<GlesRenderer>,
{
    if output_size.w <= 0 || output_size.h <= 0 {
        return Err("capture output dimensions must be positive".to_owned());
    }

    let target_size = target.spec();
    if u32::try_from(output_size.w).ok() != Some(target_size.width())
        || u32::try_from(output_size.h).ok() != Some(target_size.height())
    {
        return Err("capture target dimensions do not match the output".to_owned());
    }

    let scale = smithay::utils::Scale::from(scale);
    let damage = Rectangle::from_size(output_size);
    let mut framebuffer = renderer
        .bind(target.renderbuffer_mut())
        .map_err(|error| format!("Smithay capture framebuffer bind failed: {error}"))?;
    let mut frame = renderer
        .render(&mut framebuffer, output_size, Transform::Normal)
        .map_err(|error| format!("Smithay capture frame creation failed: {error}"))?;

    frame
        .clear(clear_color, &[damage])
        .map_err(|error| format!("Smithay capture target clear failed: {error}"))?;

    // Smithay's DRM compositor consumes elements front-to-back, then draws
    // them in reverse so alpha blending builds the same visual stack.
    for element in elements.iter().rev() {
        let source = element.src();
        let destination = element.geometry(scale);
        let element_damage = damage
            .intersection(destination)
            .map(|mut clipped| {
                clipped.loc -= destination.loc;
                clipped
            });
        if let Some(element_damage) = element_damage {
            element
                .draw(&mut frame, source, destination, &[element_damage], &[])
                .map_err(|error| format!("Smithay capture scene element rendering failed: {error}"))?;
        }
    }

    let sync = frame
        .finish()
        .map_err(|error| format!("Smithay capture frame finish failed: {error}"))?;
    renderer
        .wait(&sync)
        .map_err(|error| format!("Smithay capture render synchronization failed: {error}"))?;

    Ok(())
}
