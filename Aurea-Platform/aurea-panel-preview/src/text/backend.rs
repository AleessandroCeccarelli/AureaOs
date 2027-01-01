// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, atomic::{AtomicU64, Ordering}},
};

use aurea_font_client::{FontCatalogClient, FontCatalogWatch};
use aurea_ui_paint::{Canvas, Color, TextRunManager};

const MIN_PIXEL_SIZE: f32 = 1.0;
const MAX_PIXEL_SIZE: f32 = 256.0;
const MAX_CACHED_SIZES: usize = 16;

/// Bounded, immutable AureaOS font resources and shared UI Paint text runs.
pub(crate) struct PreviewFontBackend {
    watch: FontCatalogWatch,
    generation: AtomicU64,
    managers: Mutex<BTreeMap<u32, TextRunManager>>,
}

impl PreviewFontBackend {
    pub(crate) fn load() -> Result<Self, String> {
        let client = FontCatalogClient::session()
            .map_err(|error| format!("connect to AureaOS font catalog: {error:?}"))?;
        let watch = FontCatalogWatch::start(Arc::new(client))
            .map_err(|error| format!("start shared AureaOS font catalog watch: {error:?}"))?;
        let generation = watch.snapshot().generation().0;
        Ok(Self {
            watch,
            generation: AtomicU64::new(generation),
            managers: Mutex::new(BTreeMap::new()),
        })
    }

    pub(crate) fn draw(
        &self,
        pixels: &mut [u8],
        size: (usize, usize),
        text: &str,
        origin_x: i32,
        baseline_y: i32,
        pixel_size: f32,
        color: [u8; 3],
    ) -> Result<(), String> {
        let (width, height) = size;
        let expected = width
            .checked_mul(height)
            .and_then(|value| value.checked_mul(4))
            .ok_or_else(|| "text target dimensions overflow".to_owned())?;
        if width == 0 || height == 0 || pixels.len() != expected {
            return Err("text target buffer does not match its dimensions".to_owned());
        }
        if !pixel_size.is_finite() || !(MIN_PIXEL_SIZE..=MAX_PIXEL_SIZE).contains(&pixel_size) {
            return Err("text pixel size must be finite and between 1 and 256".to_owned());
        }
        if text.is_empty() {
            return Ok(());
        }

        // Panel Raster owns premultiplied RGBA8. UI Paint owns premultiplied
        // BGRA8, so the adapter performs an explicit channel-order conversion
        // rather than allowing either subsystem to reinterpret the other's data.
        let mut bgra = rgba_to_bgra(pixels);

        self.with_manager(pixel_size, |manager| {
            let width = u32::try_from(width)
                .map_err(|_| "text target width exceeds the canvas limit".to_owned())?;
            let height = u32::try_from(height)
                .map_err(|_| "text target height exceeds the canvas limit".to_owned())?;
            let mut canvas = Canvas::new(&mut bgra, width, height, 1)
                .ok_or_else(|| "UI Paint rejected the preview target buffer".to_owned())?;
            manager
                .draw(
                    &mut canvas,
                    origin_x as f32,
                    baseline_y as f32,
                    text,
                    Color::rgb(color[0], color[1], color[2]),
                )
                .map_err(|error| format!("draw preview text: {error:?}"))?;
            Ok(())
        })?;

        bgra_to_rgba(&bgra, pixels);
        Ok(())
    }

    fn with_manager<T>(
        &self,
        pixel_size: f32,
        operation: impl FnOnce(&mut TextRunManager) -> Result<T, String>,
    ) -> Result<T, String> {
        let snapshot = self.watch.snapshot();
        let generation = snapshot.generation().0;
        let mut managers = self
            .managers
            .lock()
            .map_err(|_| "preview text manager lock is poisoned".to_owned())?;
        if generation > self.generation.load(Ordering::Acquire) {
            managers.clear();
            self.generation.store(generation, Ordering::Release);
        }
        let key = pixel_size.to_bits();
        if !managers.contains_key(&key) {
            if managers.len() >= MAX_CACHED_SIZES {
                if let Some(oldest_size) = managers.keys().next().copied() {
                    managers.remove(&oldest_size);
                }
            }
            let manager = TextRunManager::from_snapshot(snapshot.as_ref(), pixel_size)
                .map_err(|error| format!("create shared text run manager: {error:?}"))?;
            managers.insert(key, manager);
        }
        let manager = managers
            .get_mut(&key)
            .ok_or_else(|| "preview text manager was not retained".to_owned())?;
        operation(manager)
    }
}

fn rgba_to_bgra(rgba: &[u8]) -> Vec<u8> {
    let mut bgra = Vec::with_capacity(rgba.len());
    for pixel in rgba.chunks_exact(4) {
        bgra.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
    }
    bgra
}

fn bgra_to_rgba(bgra: &[u8], rgba: &mut [u8]) {
    for (target, source) in rgba.chunks_exact_mut(4).zip(bgra.chunks_exact(4)) {
        target.copy_from_slice(&[source[2], source[1], source[0], source[3]]);
    }
}

#[cfg(test)]
mod tests {
    use super::{bgra_to_rgba, rgba_to_bgra};

    #[test]
    fn rgba_bgra_bridge_preserves_premultiplied_channels_and_alpha() {
        let rgba = [20, 10, 5, 64, 200, 100, 50, 255];
        let bgra = rgba_to_bgra(&rgba);
        assert_eq!(bgra, [5, 10, 20, 64, 50, 100, 200, 255]);

        let mut restored = [0; 8];
        bgra_to_rgba(&bgra, &mut restored);
        assert_eq!(restored, rgba);
    }
}
