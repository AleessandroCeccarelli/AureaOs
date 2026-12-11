// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Immutable still-image wallpaper data retained by one desktop render snapshot.

use std::sync::Arc;

use super::{WallpaperAsset, WallpaperFitMode, WallpaperPixels};

/// Owned still-image wallpaper source data and its immutable output fit policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WallpaperSnapshot {
    asset: WallpaperAsset,
    fit_mode: WallpaperFitMode,
    pixels: Option<Arc<WallpaperPixels>>,
}

impl WallpaperSnapshot {
    pub(super) fn new(asset: WallpaperAsset, fit_mode: WallpaperFitMode) -> Self {
        Self {
            asset,
            fit_mode,
            pixels: None,
        }
    }

    pub fn asset(&self) -> &WallpaperAsset {
        &self.asset
    }

    /// Returns the fit policy captured for this render frame.
    pub const fn fit_mode(&self) -> WallpaperFitMode {
        self.fit_mode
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
