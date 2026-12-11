// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Uploads validated CPU artwork snapshots into one renderer-local GLES cache.

use smithay::backend::{
    allocator::Fourcc,
    renderer::{element::texture::TextureBuffer, gles::GlesRenderer},
};

use crate::render::shm_buffer::ShmBufferSnapshot;

use super::{
    GlesDesktopArtwork, GlesDesktopArtworkCache, GlesDesktopArtworkError,
    MAX_DESKTOP_ARTWORK_TEXTURES,
};

impl GlesDesktopArtworkCache {
    /// Uploads an artwork snapshot once for this renderer and key revision.
    ///
    /// Reusing a key with different bytes replaces the old texture. A full
    /// cache fails explicitly instead of silently evicting an in-flight asset.
    pub(crate) fn prepare(
        &mut self,
        renderer: &mut GlesRenderer,
        key: crate::desktop::DesktopIconTextureKey,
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
}
