// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-GLES-context wallpaper texture upload and Smithay render-element creation.

use sha2::{Digest, Sha256};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            ImportMem,
            element::{Kind, texture::{TextureBuffer, TextureRenderElement}},
            gles::{GlesRenderer, GlesTexture},
        },
    },
    utils::{Logical, Point, Rectangle, Size, Transform},
};

use crate::desktop::{
    WallpaperDrawGeometry, WallpaperFitMode, WallpaperLayout, WallpaperSnapshot,
};

/// Static wallpaper texture retained by one GLES renderer/context.
pub struct GlesWallpaperTexture {
    content_key: [u8; 32],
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
        .map_err(|error| format!("GLES wallpaper texture import failed: {error}"))?;

        Ok(Some(Self { content_key, buffer }))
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
    ) -> Option<TextureRenderElement<GlesTexture>> {
        if !output_scale.is_finite() || output_scale <= 0.0 {
            return None;
        }

        let width = u32::try_from(self.buffer.texture().size().w).ok()?;
        let height = u32::try_from(self.buffer.texture().size().h).ok()?;
        let layout = WallpaperLayout::calculate(
            width,
            height,
            output_size.0,
            output_size.1,
            fit,
        )?;
        let draw = WallpaperDrawGeometry::for_output(
            layout,
            width,
            height,
            output_size.0,
            output_size.1,
        )?;

        let destination = draw.destination();
        let uv = draw.uv();
        let source = Rectangle::from_loc_and_size(
            (
                f64::from(uv.min()[0]) * f64::from(width),
                f64::from(uv.min()[1]) * f64::from(height),
            ),
            (
                f64::from(uv.max()[0] - uv.min()[0]) * f64::from(width),
                f64::from(uv.max()[1] - uv.min()[1]) * f64::from(height),
            ),
        );
        let location: Point<f64, Logical> = (
            destination.x() as f64 / output_scale,
            destination.y() as f64 / output_scale,
        )
            .into();
        let size: Size<f64, Logical> = (
            f64::from(destination.width()) / output_scale,
            f64::from(destination.height()) / output_scale,
        )
            .into();

        Some(TextureRenderElement::from_texture_buffer(
            self.buffer.clone(),
            location,
            1.0,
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
}

impl GlesWallpaperTextureCache {
    /// Returns the cached texture when content is unchanged, otherwise uploads a new one.
    pub fn prepare(
        &mut self,
        renderer: &mut GlesRenderer,
        wallpaper: &WallpaperSnapshot,
    ) -> Result<bool, String> {
        let Some(pixels) = wallpaper.pixels() else {
            self.texture = None;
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
        Ok(self.texture.is_some())
    }

    /// Builds the wallpaper element from the cached context-local texture.
    pub fn render_element(
        &self,
        output_size: (u32, u32),
        output_scale: f64,
        fit: WallpaperFitMode,
    ) -> Option<TextureRenderElement<GlesTexture>> {
        self.texture
            .as_ref()?
            .render_element(output_size, output_scale, fit)
    }

    /// Releases the cached texture, for example when the wallpaper is cleared.
    pub fn clear(&mut self) {
        self.texture = None;
    }
}
