// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-local cache for compositor-owned desktop artwork.

use std::collections::HashMap;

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
    utils::Size,
};

use crate::{desktop::DesktopIconTextureKey, render::shm_buffer::ShmBufferSnapshot};

/// Maximum number of distinct desktop artwork textures retained by one EGL context.
pub const MAX_DESKTOP_ARTWORK_TEXTURES: usize = 64;

/// One uploaded RGBA8 artwork texture and its content identity.
struct GlesDesktopArtwork {
    content_key: [u8; 32],
    buffer: TextureBuffer<GlesTexture>,
}

/// Failure while preparing a compositor-owned desktop texture.
#[derive(Debug)]
pub enum GlesDesktopArtworkError {
    InvalidDimensions,
    CacheCapacity,
    Upload(String),
}

impl std::fmt::Display for GlesDesktopArtworkError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidDimensions => {
                formatter.write_str("Desktop artwork dimensions are invalid")
            }
            Self::CacheCapacity => formatter.write_str("Desktop artwork texture cache is full"),
            Self::Upload(error) => write!(formatter, "GLES desktop artwork upload failed: {error}"),
        }
    }
}

impl std::error::Error for GlesDesktopArtworkError {}

/// Texture cache owned by exactly one GLES renderer/EGL context.
///
/// The cache deliberately accepts already validated CPU snapshots: filesystem
/// access and asset-root policy stay outside the render loop and outside GLES.
#[derive(Default)]
pub struct GlesDesktopArtworkCache {
    textures: HashMap<DesktopIconTextureKey, GlesDesktopArtwork>,
}

impl GlesDesktopArtworkCache {
    /// Uploads an artwork snapshot once for this renderer and key revision.
    ///
    /// Reusing a key with different bytes replaces the old texture. A full
    /// cache fails explicitly instead of silently evicting an in-flight asset.
    pub(crate) fn prepare(
        &mut self,
        renderer: &mut GlesRenderer,
        key: DesktopIconTextureKey,
        snapshot: ShmBufferSnapshot,
    ) -> Result<bool, GlesDesktopArtworkError> {
        let snapshot = snapshot.into_rgba8();
        if snapshot.width() == 0
            || snapshot.height() == 0
            || snapshot.width() > 256
            || snapshot.height() > 256
        {
            return Err(GlesDesktopArtworkError::InvalidDimensions);
        }

        let content_key = *snapshot.content_fingerprint();

        if self
            .textures
            .get(&key)
            .is_some_and(|cached| cached.content_key == content_key)
        {
            return Ok(false);
        }

        if !self.textures.contains_key(&key) && self.textures.len() >= MAX_DESKTOP_ARTWORK_TEXTURES
        {
            return Err(GlesDesktopArtworkError::CacheCapacity);
        }

        let width = i32::try_from(snapshot.width())
            .map_err(|_| GlesDesktopArtworkError::InvalidDimensions)?;
        let height = i32::try_from(snapshot.height())
            .map_err(|_| GlesDesktopArtworkError::InvalidDimensions)?;
        let buffer = TextureBuffer::from_memory(
            renderer,
            snapshot.pixels(),
            Fourcc::Abgr8888,
            (width, height),
            false,
            1,
            smithay::utils::Transform::Normal,
            None,
        )
        .map_err(|error| GlesDesktopArtworkError::Upload(error.to_string()))?;

        self.textures.insert(
            key,
            GlesDesktopArtwork {
                content_key,
                buffer,
            },
        );
        Ok(true)
    }

    /// Creates an output-local texture element for a previously uploaded asset.
    pub(crate) fn render_element(
        &self,
        key: &DesktopIconTextureKey,
        location: (f64, f64),
        size: (i32, i32),
        output_scale: f64,
        kind: Kind,
    ) -> Option<TextureRenderElement<GlesTexture>> {
        self.render_element_with_alpha(key, location, size, output_scale, 1.0, kind)
    }

    /// Creates an output-local texture element with compositor-controlled opacity.
    pub(crate) fn render_element_with_alpha(
        &self,
        key: &DesktopIconTextureKey,
        location: (f64, f64),
        size: (i32, i32),
        output_scale: f64,
        alpha: f32,
        kind: Kind,
    ) -> Option<TextureRenderElement<GlesTexture>> {
        if size.0 <= 0
            || size.1 <= 0
            || !location.0.is_finite()
            || !location.1.is_finite()
            || !output_scale.is_finite()
            || output_scale <= 0.0
            || !alpha.is_finite()
        {
            return None;
        }

        let artwork = self.textures.get(key)?;
        let location = (location.0 / output_scale, location.1 / output_scale);
        let size: Size<i32, smithay::utils::Logical> = (
            (f64::from(size.0) / output_scale).round() as i32,
            (f64::from(size.1) / output_scale).round() as i32,
        )
            .into();
        Some(TextureRenderElement::from_texture_buffer(
            location,
            &artwork.buffer,
            Some(alpha.clamp(0.0, 1.0)),
            None,
            Some(size),
            kind,
        ))
    }

    /// Retains only the supplied keys for one dynamic artwork family.
    ///
    /// This keeps frequently refreshed previews from consuming the bounded
    /// renderer cache with obsolete buffer revisions.
    pub(crate) fn retain_asset_keys(
        &mut self,
        asset_id: &'static str,
        retained: &[DesktopIconTextureKey],
    ) {
        self.textures
            .retain(|key, _| key.asset_id != asset_id || retained.contains(key));
    }

    /// Releases every artwork texture owned by this renderer-local cache.
    pub fn clear(&mut self) {
        self.textures.clear();
    }

    /// Returns the number of retained artwork variants.
    pub fn len(&self) -> usize {
        self.textures.len()
    }

    /// Returns whether no artwork textures are retained.
    pub fn is_empty(&self) -> bool {
        self.textures.is_empty()
    }
}
