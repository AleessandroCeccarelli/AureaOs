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

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use super::{WallpaperAsset, WallpaperDecodeService, WallpaperDecodeServiceError, WallpaperPixels};

/// Owns wallpaper decoding and the latest decoded CPU image independently of a renderer.
pub struct WallpaperRuntime {
    decoder: Option<WallpaperDecodeService>,
    selected_asset_key: Option<(String, [u8; 32])>,
    fallback_requested: bool,
    pending_submission: Option<WallpaperAsset>,
    pixels: Option<Arc<WallpaperPixels>>,
    decoder_retry_at: Option<Instant>,
}

impl WallpaperRuntime {
    /// Starts the bounded decode worker. Startup failures are retried by `refresh`.
    pub fn new() -> Self {
        match WallpaperDecodeService::new() {
            Ok(decoder) => Self {
                decoder: Some(decoder),
                selected_asset_key: None,
                fallback_requested: false,
                pending_submission: None,
                pixels: None,
                decoder_retry_at: None,
            },
            Err(error) => {
                eprintln!("AureaOS wallpaper: unable to start decode worker: {error}");
                tracing::error!(%error, "Unable to start wallpaper decode worker");
                Self {
                    decoder: None,
                    selected_asset_key: None,
                    fallback_requested: false,
                    pending_submission: None,
                    pixels: None,
                    decoder_retry_at: Some(Instant::now() + Duration::from_secs(1)),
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
        let selected_key = selected.map(|asset| (asset.id().to_owned(), asset.fingerprint()));
        if selected_key != self.selected_asset_key {
            self.selected_asset_key = selected_key;
            self.fallback_requested = false;
            self.pending_submission = None;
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
            if self.decoder.is_none() {
                self.pending_submission = selected.cloned();
            }
            if let Some(error) = self
                .decoder
                .as_mut()
                .and_then(|decoder| decoder.select(selected.cloned()).err())
            {
                match error {
                    WallpaperDecodeServiceError::Worker(
                        aurea_media::DecodeWorkerError::QueueFull,
                    ) => {
                        self.pending_submission = selected.cloned();
                        tracing::debug!(
                            "Wallpaper decode queue is full; selected wallpaper will be retried"
                        );
                    }
                    WallpaperDecodeServiceError::Worker(
                        aurea_media::DecodeWorkerError::WorkerStopped,
                    ) => {
                        self.decoder = None;
                        self.pending_submission = selected.cloned();
                        self.decoder_retry_at =
                            Some(Instant::now() + Duration::from_secs(1));
                        Self::log_decode_error(
                            &WallpaperDecodeServiceError::Worker(
                                aurea_media::DecodeWorkerError::WorkerStopped,
                            ),
                        );
                    }
                    error => {
                        Self::log_decode_error(&error);
                    }
                }
                return None;
            }
        }

        // A failed worker must not permanently disable wallpaper rendering.
        // Retry startup with a bounded delay, then resubmit the currently selected
        // asset to the fresh worker rather than retaining a dead service forever.
        if self.decoder.is_none() {
            if selected.is_none()
                || self.decoder_retry_at.is_some_and(|retry_at| Instant::now() < retry_at)
            {
                return None;
            }
            match WallpaperDecodeService::new() {
                Ok(decoder) => {
                    self.decoder = Some(decoder);
                    self.decoder_retry_at = None;
                    self.pending_submission = selected.cloned();
                    eprintln!(
                        "AureaOS wallpaper: decode worker restarted; resubmitting selected wallpaper"
                    );
                }
                Err(error) => {
                    self.decoder_retry_at = Some(Instant::now() + Duration::from_secs(1));
                    Self::log_decode_error(&WallpaperDecodeServiceError::WorkerStart(error));
                    return None;
                }
            }
        }

        if self.decoder.is_none() {
            return None;
        }

        if let Some(asset) = self.pending_submission.clone() {
            let submission = self
                .decoder
                .as_mut()
                .expect("decoder availability was checked")
                .select(Some(asset));
            match submission {
                Ok(_) => self.pending_submission = None,
                Err(WallpaperDecodeServiceError::Worker(
                    aurea_media::DecodeWorkerError::QueueFull,
                )) => return None,
                Err(WallpaperDecodeServiceError::Worker(
                    aurea_media::DecodeWorkerError::WorkerStopped,
                )) => {
                    self.decoder = None;
                    self.decoder_retry_at = Some(Instant::now() + Duration::from_secs(1));
                    Self::log_decode_error(
                        &WallpaperDecodeServiceError::Worker(
                            aurea_media::DecodeWorkerError::WorkerStopped,
                        ),
                    );
                    return None;
                }
                Err(error) => {
                    self.pending_submission = None;
                    Self::log_decode_error(&error);
                    return None;
                }
            }
        }

        // Keep only the error: the successful poll's borrowed decoded image is
        // not needed here, and must not keep the decoder borrowed during recovery.
        let poll_error = self
            .decoder
            .as_mut()
            .expect("decoder availability was checked")
            .poll()
            .err();
        if let Some(error) = poll_error {
            let worker_stopped = matches!(
                error,
                WallpaperDecodeServiceError::Worker(aurea_media::DecodeWorkerError::WorkerStopped)
            );
            Self::log_decode_error(&error);
            if worker_stopped {
                self.decoder = None;
                self.pending_submission = selected.cloned();
                self.decoder_retry_at = Some(Instant::now() + Duration::from_secs(1));
                return None;
            }
            let can_fallback = matches!(
                error,
                WallpaperDecodeServiceError::Decode(_)
                    | WallpaperDecodeServiceError::InvalidPixels(_)
            );
            let selected_is_default =
                selected.is_some_and(|asset| asset.id() == "aureaos-blue-flow");
            if can_fallback && !selected_is_default && !self.fallback_requested {
                if let Some(default_asset) = WallpaperAsset::default_wallpaper() {
                    let fallback_result = self
                        .decoder
                        .as_mut()
                        .expect("decoder remains available after a decode error")
                        .select(Some(default_asset.clone()));
                    match fallback_result {
                        Ok(_) => {
                            self.fallback_requested = true;
                            eprintln!(
                                "AureaOS wallpaper: selected image failed to decode; retrying with the built-in AureaOS wallpaper"
                            );
                        }
                        Err(WallpaperDecodeServiceError::Worker(
                            aurea_media::DecodeWorkerError::QueueFull,
                        )) => {
                            self.fallback_requested = true;
                            self.pending_submission = Some(default_asset);
                            tracing::debug!(
                                "Wallpaper decode queue is full; built-in fallback will be retried"
                            );
                        }
                        Err(fallback_error) => {
                            Self::log_decode_error(&fallback_error);
                        }
                    }
                }
            }
            return self.pixels.clone();
        }

        if self.pixels.is_none() {
            if let Some(decoded) = self
                .decoder
                .as_mut()
                .and_then(WallpaperDecodeService::take_ready)
            {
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

    /// Returns whether a selected wallpaper is still waiting for CPU decoding.
    ///
    /// A selected asset remains pending while a failed worker awaits bounded retry.
    pub fn decode_pending(&self) -> bool {
        self.pending_submission.is_some()
            || (self.decoder.is_none() && self.selected_asset_key.is_some() && self.pixels.is_none())
            || self
                .decoder
                .as_ref()
                .is_some_and(|decoder| decoder.pending_key().is_some())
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
    fn invalid_user_wallpaper_falls_back_to_the_built_in_asset() {
        let invalid = WallpaperAsset::from_bytes("invalid-user-wallpaper", b"BM".to_vec())
            .expect("BMP signature is accepted before decoding");
        let expected = WallpaperAsset::default_wallpaper()
            .and_then(|asset| asset.dimensions())
            .expect("built-in wallpaper dimensions");

        let mut runtime = WallpaperRuntime::new();
        let mut decoded = None;
        for _ in 0..10_000 {
            if let Some(pixels) = runtime.refresh(Some(&invalid)) {
                decoded = Some(pixels);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }

        let pixels = decoded.expect("built-in wallpaper fallback should decode");
        assert_eq!(pixels.width(), expected.width());
        assert_eq!(pixels.height(), expected.height());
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
