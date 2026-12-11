// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-local cache for compositor-owned desktop artwork.

use std::collections::HashMap;

use smithay::backend::renderer::gles::GlesTexture;

use crate::desktop::DesktopIconTextureKey;

#[path = "desktop_artwork/lifecycle.rs"]
mod lifecycle;

#[path = "desktop_artwork/render.rs"]
mod render;

#[path = "desktop_artwork/upload.rs"]
mod upload;

/// Maximum number of distinct desktop artwork textures retained by one EGL context.
pub const MAX_DESKTOP_ARTWORK_TEXTURES: usize = 64;

/// One uploaded RGBA8 artwork texture and its content identity.
struct GlesDesktopArtwork {
    content_key: [u8; 32],
    buffer: smithay::backend::renderer::element::texture::TextureBuffer<GlesTexture>,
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
