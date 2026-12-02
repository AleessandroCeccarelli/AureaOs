// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-GLES-context wallpaper texture upload and Smithay render-element creation.

use std::cell::Cell;

use sha2::{Digest, Sha256};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{
                Kind,
                texture::{TextureBuffer, TextureRenderElement},
            },
            gles::{GlesRenderer, GlesTexture},
        },
    },
    utils::{Logical, Rectangle, Size, Transform},
};

use crate::desktop::{WallpaperDrawGeometry, WallpaperFitMode, WallpaperLayout, WallpaperSnapshot};

/// Static wallpaper texture retained by one GLES renderer/context.
pub struct GlesWallpaperTexture {
    content_key: [u8; 32],
    width: u32,
    height: u32,
    buffer: TextureBuffer<GlesTexture>,
}

impl GlesWallpaperTexture {
    /// Imports decoded RGBA8 pixels once into this renderer's own GLES context.
    pub fn new(
        renderer: &mut GlesRenderer,
        wallpaper: &WallpaperSnapshot,
    ) -> Result<Option<Self>, String> {
        let Some(pixels) = wallpaper.pixels() else {
            return Ok(None);
        };

        let width = i32::try_from(pixels.width())
            .map_err(|_| "Wallpaper width exceeds GLES texture limits".to_owned())?;
        let height = i32::try_from(pixels.height())
            .map_err(|_| "Wallpaper height exceeds GLES texture limits".to_owned())?;

        // RGBA byte order in memory maps to DRM_FORMAT_ABGR8888 on little-endian
        // systems. This keeps the decoder's R,G,B,A channel order unchanged.
        let mut hasher = Sha256::new();
        hasher.update(width.to_ne_bytes());
        hasher.update(height.to_ne_bytes());
        hasher.update(pixels.rgba8());
        let content_key: [u8; 32] = hasher.finalize().into();

        let buffer = TextureBuffer::from_memory(
            renderer,
            pixels.rgba8(),
            Fourcc::Abgr8888,
            (width, height),
            false,
            1,
            Transform::Normal,
            None,
        )
        .map_err(|error| {
            let message = format!("GLES wallpaper texture import failed: {error}");
            eprintln!("AureaOS graphics: {message}");
            message
        })?;

        eprintln!(
            "AureaOS graphics: wallpaper texture uploaded; size={}x{} rgba_bytes={} format=ABGR8888",
            width,
            height,
            pixels.byte_len()
        );

        Ok(Some(Self {
            content_key,
            width: width as u32,
            height: height as u32,
            buffer,
        }))
    }

    /// Stable content identity used to avoid redundant uploads.
    pub const fn content_key(&self) -> &[u8; 32] {
        &self.content_key
    }

    /// Creates a Smithay texture element for one output, preserving wallpaper fit and crop.
    pub fn render_element(
        &self,
        output_size: (u32, u32),
        output_scale: f64,
        fit: WallpaperFitMode,
        horizontal_offset: i32,
    ) -> Option<TextureRenderElement<GlesTexture>> {
        if !output_scale.is_finite() || output_scale <= 0.0 {
            return None;
        }

        let layout =
            WallpaperLayout::calculate(self.width, self.height, output_size.0, output_size.1, fit)?;
        let draw = WallpaperDrawGeometry::for_output(
            layout,
            self.width,
            self.height,
            output_size.0,
            output_size.1,
        )?;

        let destination = draw.destination();
        let uv = draw.uv();
        // Smithay 0.7 expects the element location and size in output-local
        // logical coordinates. Layout/crop geometry is calculated in physical
        // output pixels, while the scale-1 texture's source coordinates remain
        // numerically equal to its pixel coordinates.
        let source: Rectangle<f64, Logical> = Rectangle::new(
            (
                f64::from(uv.min()[0]) * f64::from(self.width),
                f64::from(uv.min()[1]) * f64::from(self.height),
            )
                .into(),
            (
                f64::from(uv.max()[0] - uv.min()[0]) * f64::from(self.width),
                f64::from(uv.max()[1] - uv.min()[1]) * f64::from(self.height),
            )
                .into(),
        );
        let location: (f64, f64) = (
            (destination.x() + i64::from(horizontal_offset)) as f64 / output_scale,
            destination.y() as f64 / output_scale,
        );
        let size: Size<i32, Logical> = (
            (f64::from(destination.width()) / output_scale).round() as i32,
            (f64::from(destination.height()) / output_scale).round() as i32,
        )
            .into();

        Some(TextureRenderElement::from_texture_buffer(
            location,
            &self.buffer,
            None,
            Some(source),
            Some(size),
            Kind::Unspecified,
        ))
    }
}

/// One renderer-local cache entry; never share it between independent EGL contexts.
#[derive(Default)]
pub struct GlesWallpaperTextureCache {
    texture: Option<GlesWallpaperTexture>,
    geometry_warning_logged: Cell<bool>,
}

impl GlesWallpaperTextureCache {
    /// Returns the cached texture when content is unchanged, otherwise uploads a new one.
    pub fn prepare(
        &mut self,
        renderer: &mut GlesRenderer,
        wallpaper: &WallpaperSnapshot,
    ) -> Result<bool, String> {
        let Some(pixels) = wallpaper.pixels() else {
            if self.texture.take().is_some() {
                eprintln!(
                    "AureaOS graphics: wallpaper texture cache released; decoded pixels unavailable"
                );
            }
            return Ok(false);
        };

        let width = i32::try_from(pixels.width())
            .map_err(|_| "Wallpaper width exceeds GLES texture limits".to_owned())?;
        let height = i32::try_from(pixels.height())
            .map_err(|_| "Wallpaper height exceeds GLES texture limits".to_owned())?;
        let mut hasher = Sha256::new();
        hasher.update(width.to_ne_bytes());
        hasher.update(height.to_ne_bytes());
        hasher.update(pixels.rgba8());
        let content_key: [u8; 32] = hasher.finalize().into();

        if self
            .texture
            .as_ref()
            .is_some_and(|cached| cached.content_key() == &content_key)
        {
            return Ok(true);
        }

        self.texture = GlesWallpaperTexture::new(renderer, wallpaper)?;
        self.geometry_warning_logged.set(false);
        if self.texture.is_none() {
            eprintln!(
                "AureaOS graphics: wallpaper texture upload skipped; snapshot has no decoded pixels"
            );
        }
        Ok(self.texture.is_some())
    }

    /// Builds the wallpaper element from the cached context-local texture.
    pub fn render_element(
        &self,
        output_size: (u32, u32),
        output_scale: f64,
        fit: WallpaperFitMode,
        horizontal_offset: i32,
    ) -> Option<TextureRenderElement<GlesTexture>> {
        let texture = self.texture.as_ref()?;
        let element = texture.render_element(output_size, output_scale, fit, horizontal_offset);
        if element.is_none() && !self.geometry_warning_logged.get() {
            eprintln!(
                "AureaOS graphics: wallpaper render element unavailable; source={}x{} output={}x{} scale={} fit={:?}",
                texture.width, texture.height, output_size.0, output_size.1, output_scale, fit
            );
            self.geometry_warning_logged.set(true);
        } else if element.is_some() {
            self.geometry_warning_logged.set(false);
        }
        element
    }

    /// Releases the cached texture, for example when the wallpaper is cleared.
    pub fn clear(&mut self) {
        if self.texture.take().is_some() {
            eprintln!("AureaOS graphics: wallpaper texture cache cleared");
        }
        self.geometry_warning_logged.set(false);
    }
}
