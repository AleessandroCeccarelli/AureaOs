// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-independent asynchronous ownership of the selected wallpaper pixels.
//!
//! This runtime deliberately knows nothing about EGL, GLES or DRM.
//! It turns the selected compressed asset into shared, immutable RGBA8 pixels;
//! each renderer/device is responsible for uploading those pixels into its own
//! graphics context.

use std::sync::Arc;

use sha2::{Digest, Sha256};

use super::{WallpaperAsset, WallpaperDecodeService, WallpaperDecodeServiceError, WallpaperPixels};

/// Owns wallpaper decoding and the latest decoded CPU image independently of a renderer.
pub struct WallpaperRuntime {
    decoder: Option<WallpaperDecodeService>,
    selected_asset_key: Option<(String, [u8; 32])>,
    pixels: Option<Arc<WallpaperPixels>>,
}

impl WallpaperRuntime {
    /// Starts the bounded decode worker. Failure leaves the runtime unavailable,
    /// allowing the desktop to keep rendering its background color.
    pub fn new() -> Self {
        match WallpaperDecodeService::new() {
            Ok(decoder) => Self {
                decoder: Some(decoder),
                selected_asset_key: None,
                pixels: None,
            },
            Err(error) => {
                eprintln!("AureaOS wallpaper: unable to start decode worker: {error}");
                tracing::error!(%error, "Unable to start wallpaper decode worker");
                Self {
                    decoder: None,
                    selected_asset_key: None,
                    pixels: None,
                }
            }
        }
    }

    /// Reconciles the selected asset and polls the worker without blocking.
    ///
    /// Returns an Arc to immutable decoded pixels when available. Repeated calls
    /// for the same asset reuse the completed CPU buffer instead of decoding it
    /// again. A changed or cleared selection invalidates the previous pixels.
    pub fn refresh(&mut self, selected: Option<&WallpaperAsset>) -> Option<Arc<WallpaperPixels>> {
        let selected_key = selected.map(|asset| {
            let digest: [u8; 32] = Sha256::digest(asset.bytes()).into();
            (asset.id().to_owned(), digest)
        });
        if selected_key != self.selected_asset_key {
            self.selected_asset_key = selected_key;
            self.pixels = None;
            match selected {
                Some(asset) => eprintln!(
                    "AureaOS wallpaper: selected asset id={} compressed_bytes={}",
                    asset.id(),
                    asset.bytes().len()
                ),
                None => eprintln!(
                    "AureaOS wallpaper: selection cleared; desktop background will be used"
                ),
            }
            let Some(decoder) = self.decoder.as_mut() else {
                return None;
            };
            if let Err(error) = decoder.select(selected.cloned()) {
                Self::log_decode_error(&error);
                return None;
            }
        }

        let Some(decoder) = self.decoder.as_mut() else {
            return None;
        };

        if let Err(error) = decoder.poll() {
            Self::log_decode_error(&error);
            return self.pixels.clone();
        }

        if self.pixels.is_none() {
            if let Some(decoded) = decoder.take_ready() {
                let pixels = decoded.into_pixels();
                eprintln!(
                    "AureaOS wallpaper: decode completed; width={} height={} rgba_bytes={}",
                    pixels.width(),
                    pixels.height(),
                    pixels.byte_len()
                );
                self.pixels = Some(Arc::new(pixels));
            }
        }

        self.pixels.clone()
    }

    /// Returns the currently retained decoded pixels, if the selected asset is ready.
    pub fn pixels(&self) -> Option<Arc<WallpaperPixels>> {
        self.pixels.clone()
    }

    fn log_decode_error(error: &WallpaperDecodeServiceError) {
        eprintln!(
            "AureaOS wallpaper: decode pipeline error; desktop background remains active: {error}"
        );
        tracing::warn!(%error, "Desktop wallpaper is not ready; using desktop background");
    }
}

impl Default for WallpaperRuntime {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::WallpaperRuntime;
    use crate::desktop::wallpaper::WallpaperAsset;

    #[test]
    fn refresh_is_non_blocking_and_reuses_the_decoded_pixels() {
        let asset = WallpaperAsset::default_wallpaper().unwrap();
        let mut runtime = WallpaperRuntime::new();

        let mut decoded = None;
        for _ in 0..10_000 {
            if let Some(pixels) = runtime.refresh(Some(&asset)) {
                decoded = Some(pixels);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }

        let first = decoded.expect("wallpaper decode should complete");
        let second = runtime.refresh(Some(&asset)).unwrap();
        assert!(std::sync::Arc::ptr_eq(&first, &second));
    }

    #[test]
    fn clearing_the_selection_releases_the_previous_pixel_buffer() {
        let asset = WallpaperAsset::default_wallpaper().unwrap();
        let mut runtime = WallpaperRuntime::new();

        for _ in 0..10_000 {
            if runtime.refresh(Some(&asset)).is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }

        assert!(runtime.pixels().is_some());
        assert!(runtime.refresh(None).is_none());
        assert!(runtime.pixels().is_none());
    }
}
