// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable still-image wallpaper data retained by one desktop render snapshot.

use std::sync::Arc;

use super::{WallpaperAsset, WallpaperPixels};

/// Owned still-image wallpaper source data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WallpaperSnapshot {
    asset: WallpaperAsset,
    pixels: Option<Arc<WallpaperPixels>>,
}

impl WallpaperSnapshot {
    pub(super) fn new(asset: WallpaperAsset) -> Self {
        Self {
            asset,
            pixels: None,
        }
    }

    pub fn asset(&self) -> &WallpaperAsset {
        &self.asset
    }

    pub(crate) fn with_pixels(mut self, pixels: Option<Arc<WallpaperPixels>>) -> Self {
        self.pixels = pixels;
        self
    }

    /// Returns decoded immutable RGBA8 pixels when the asynchronous decoder is ready.
    pub fn pixels(&self) -> Option<&Arc<WallpaperPixels>> {
        self.pixels.as_ref()
    }
}
