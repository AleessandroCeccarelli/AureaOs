// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded renderer-local GLES shadows for top-level windows.
//!
//! Shadow pixels are rasterized once per geometry/theme recipe and reused.
//! The CPU work is bounded by the cache and texture-size limits; no per-frame
//! blur pass or additional GPU render target is introduced.

use std::collections::{HashMap, VecDeque};

use aurea_desktop_api::appearance::ColorScheme;
use aurea_human_interfaces::{ElevationRole, resolve_shadow};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::{
    element::{
        Kind,
        texture::{TextureBuffer, TextureRenderElement},
    },
    gles::{GlesRenderer, GlesTexture},
};
use smithay::utils::{Size, Transform};

use crate::render::RenderScene;

const MAX_SHADOW_TEXTURES: usize = 24;
const MAX_SHADOW_DIMENSION: i32 = 4096;
const MAX_SHADOW_PIXELS: usize = 8 * 1024 * 1024;

/// Texture identity includes every input that changes the rasterized result.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct ShadowKey {
    width: i32,
    height: i32,
    radius: u32,
    blur: u32,
    red: u8,
    green: u8,
    blue: u8,
    alpha: u8,
}

#[derive(Default)]
pub struct GlesWindowShadowCache {
    textures: HashMap<ShadowKey, TextureBuffer<GlesTexture>>,
    recency: VecDeque<ShadowKey>,
}

impl GlesWindowShadowCache {
    /// Returns shadows behind visible top-level windows in Smithay front-to-back order.
    pub fn render_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        output_origin: (i32, i32),
        output_scale: f64,
    ) -> Result<Vec<TextureRenderElement<GlesTexture>>, String> {
        if !output_scale.is_finite() || output_scale <= 0.0 {
            return Ok(Vec::new());
        }

        let style = scene.window_style().surface.shadow;
        if style.elevation == aurea_desktop_api::window_style::WindowElevation::Flat
            || style.opacity <= 0.0
            || style.blur_radius <= 0.0
        {
            return Ok(Vec::new());
        }

        let scheme = match scene.context_menu_theme() {
            crate::desktop::DesktopTheme::Light => ColorScheme::Light,
            crate::desktop::DesktopTheme::Dark => ColorScheme::Dark,
        };
        let elevation = match style.elevation {
            aurea_desktop_api::window_style::WindowElevation::Dialog
            | aurea_desktop_api::window_style::WindowElevation::Menu => ElevationRole::Strong,
            _ => ElevationRole::Soft,
        };
        let Some(recipe) = resolve_shadow(elevation, scheme) else {
            return Ok(Vec::new());
        };

        let blur = recipe.blur_radius.ceil().clamp(1.0, 96.0) as i32;
        let pad = blur.saturating_mul(2).saturating_add(2);
        let radius = scene.window_style().surface.corner_radius.max(0.0);
        let color_alpha =
            ((f32::from(recipe.color.alpha) / 255.0) * style.opacity.clamp(0.0, 1.0) * 255.0)
                .round() as u8;
        if color_alpha == 0 {
            return Ok(Vec::new());
        }

        let mut elements = Vec::with_capacity(scene.window_chrome().len());
        for window in scene.window_chrome() {
            if window.size.w <= 0 || window.size.h <= 0 {
                continue;
            }
            let width = window.size.w.saturating_add(pad.saturating_mul(2));
            let height = window.size.h.saturating_add(pad.saturating_mul(2));
            if width > MAX_SHADOW_DIMENSION
                || height > MAX_SHADOW_DIMENSION
                || (width as usize).saturating_mul(height as usize) > MAX_SHADOW_PIXELS
            {
                continue;
            }

            let key = ShadowKey {
                width,
                height,
                radius: radius.round().max(0.0) as u32,
                blur: blur as u32,
                red: recipe.color.red,
                green: recipe.color.green,
                blue: recipe.color.blue,
                alpha: color_alpha,
            };
            match self.textures.entry(key) {
                std::collections::hash_map::Entry::Vacant(entry) => {
                    let pixels = rasterize_shadow(key, pad)?;
                    let texture = TextureBuffer::from_memory(
                        renderer,
                        &pixels,
                        Fourcc::Abgr8888,
                        Size::from((width, height)),
                        false,
                        1,
                        Transform::Normal,
                        None,
                    )
                    .map_err(|error| format!("Window shadow texture upload failed: {error}"))?;
                    entry.insert(texture);
                    self.recency.push_back(key);
                    while self.textures.len() > MAX_SHADOW_TEXTURES {
                        if let Some(oldest) = self.recency.pop_front() {
                            self.textures.remove(&oldest);
                        } else {
                            break;
                        }
                    }
                }
                std::collections::hash_map::Entry::Occupied(_) => {
                    self.recency.retain(|entry| *entry != key);
                    self.recency.push_back(key);
                }
            }

            if let Some(texture) = self.textures.get(&key) {
                let x = window
                    .location
                    .x
                    .saturating_sub(output_origin.0)
                    .saturating_sub(pad)
                    .saturating_add(recipe.offset_x.round() as i32);
                let y = window
                    .location
                    .y
                    .saturating_sub(output_origin.1)
                    .saturating_sub(pad)
                    .saturating_add(recipe.offset_y.round() as i32);
                elements.push(TextureRenderElement::from_texture_buffer(
                    (f64::from(x), f64::from(y)),
                    texture,
                    Some(1.0),
                    None,
                    Some((width, height).into()),
                    Kind::Unspecified,
                ));
            }
        }
        Ok(elements)
    }

    /// Releases renderer-owned textures before their EGL context is torn down.
    pub fn clear(&mut self) {
        self.textures.clear();
        self.recency.clear();
    }
}

fn rasterize_shadow(key: ShadowKey, pad: i32) -> Result<Vec<u8>, String> {
    let count = (key.width as usize)
        .checked_mul(key.height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| "Window shadow allocation overflow".to_owned())?;
    if count > MAX_SHADOW_PIXELS * 4 {
        return Err("Window shadow exceeds the rasterization budget".to_owned());
    }
    let mut pixels = vec![0_u8; count];
    let body_w = key.width - pad * 2;
    let body_h = key.height - pad * 2;
    let radius = key.radius.min((body_w.min(body_h) / 2) as u32) as f32;
    let sigma = (key.blur as f32 * 0.5).max(0.75);
    let extent = sigma * 3.0;

    for y in 0..key.height {
        for x in 0..key.width {
            let px = x as f32 - pad as f32;
            let py = y as f32 - pad as f32;
            let qx = (px - body_w as f32 * 0.5).abs() - (body_w as f32 * 0.5 - radius);
            let qy = (py - body_h as f32 * 0.5).abs() - (body_h as f32 * 0.5 - radius);
            let outside = qx.max(0.0).hypot(qy.max(0.0));
            let inside = qx.max(qy).min(0.0);
            let signed_distance = outside + inside - radius;
            if signed_distance <= 0.0 {
                continue;
            }
            let distance = signed_distance;
            if distance > extent {
                continue;
            }
            let falloff = (-0.5 * (distance / sigma).powi(2)).exp();
            let edge = (1.0 - distance / extent).clamp(0.0, 1.0);
            let alpha = (falloff * edge * f32::from(key.alpha)).round() as u8;
            let offset = (y as usize * key.width as usize + x as usize) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[key.red, key.green, key.blue, alpha]);
        }
    }
    Ok(pixels)
}
