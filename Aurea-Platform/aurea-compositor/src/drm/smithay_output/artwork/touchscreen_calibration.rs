// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Full-output target artwork for guided touchscreen calibration.

use super::*;

impl SmithayDrmOutput {
    pub(in crate::drm::smithay_output) fn prepare_touchscreen_calibration_artwork(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        target: &RenderTarget,
        output_origin: (i32, i32),
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        const ASSET: &str = "system:touchscreen-calibration-target";
        let Some((device, _, position, ready)) =
            scene
                .touchscreen_calibrations()
                .iter()
                .find(|(device, _, _, _)| {
                    scene
                        .touchscreen_calibration_output_origins()
                        .iter()
                        .any(|(owner, x, y, _)| owner == device && (*x, *y) == output_origin)
                })
        else {
            self.desktop_artwork_cache.retain_asset_keys(ASSET, &[]);
            self.desktop_artwork_snapshots
                .retain(|key, _| key.asset_id != ASSET);
            return Ok(());
        };
        let Some((x, y)) = (*position).filter(|_| !*ready) else {
            self.desktop_artwork_cache.retain_asset_keys(ASSET, &[]);
            self.desktop_artwork_snapshots
                .retain(|key, _| key.asset_id != ASSET);
            return Ok(());
        };
        if !x.is_finite() || !y.is_finite() {
            self.desktop_artwork_cache.retain_asset_keys(ASSET, &[]);
            self.desktop_artwork_snapshots
                .retain(|key, _| key.asset_id != ASSET);
            return Ok(());
        }

        let scale = target.effective_scale();
        let width = i32::try_from(target.width())
            .map_err(|_| "Touchscreen calibration output width exceeds GLES bounds")?;
        let height = i32::try_from(target.height())
            .map_err(|_| "Touchscreen calibration output height exceeds GLES bounds")?;
        if width <= 0 || height <= 0 || !scale.is_finite() || scale <= 0.0 {
            return Ok(());
        }

        let key = DesktopIconTextureKey {
            asset_id: ASSET,
            revision: u64::from(device.0)
                ^ ((scene
                    .touchscreen_calibrations()
                    .iter()
                    .find(|entry| entry.0 == *device)
                    .map_or(0, |entry| entry.1) as u64)
                    << 32),
            pixel_size: 64,
        };
        if !self.desktop_artwork_snapshots.contains_key(&key) {
            let mut pixels = vec![0_u8; 64 * 64 * 4];
            let accent = match scene.context_menu_theme() {
                DesktopTheme::Light => [0, 92, 190, 255],
                DesktopTheme::Dark => [100, 175, 255, 255],
            };
            for py in 0..64_i32 {
                for px in 0..64_i32 {
                    let dx = px - 32;
                    let dy = py - 32;
                    let radius = (dx * dx + dy * dy) as f64;
                    let ring = (radius >= 19.0_f64.powi(2) && radius <= 22.0_f64.powi(2))
                        || (radius <= 8.0_f64.powi(2));
                    let cross =
                        (dx.abs() <= 1 && dy.abs() <= 29) || (dy.abs() <= 1 && dx.abs() <= 29);
                    if ring || cross {
                        let offset = ((py as usize * 64) + px as usize) * 4;
                        pixels[offset..offset + 4].copy_from_slice(&accent);
                    }
                }
            }
            let snapshot = crate::render::shm_buffer::ShmBufferSnapshot::from_rgba8(64, 64, pixels)
                .map_err(|error| {
                    format!("Touchscreen calibration target snapshot is invalid: {error}")
                })?;
            self.desktop_artwork_snapshots.insert(key, Some(snapshot));
        }
        let snapshot = self
            .desktop_artwork_snapshots
            .get(&key)
            .and_then(Option::as_ref)
            .ok_or_else(|| "Touchscreen calibration target snapshot is unavailable".to_owned())?;
        self.desktop_artwork_cache
            .prepare(renderer, key, snapshot.clone())
            .map_err(|error| format!("Touchscreen calibration target upload failed: {error}"))?;
        let size = (64.0 * scale).round().clamp(48.0, 128.0) as i32;
        let transform = scene
            .touchscreen_calibration_output_origins()
            .iter()
            .find(|(owner, origin_x, origin_y, _)| {
                *owner == *device && (*origin_x, *origin_y) == output_origin
            })
            .map(|(_, _, _, transform)| *transform)
            .unwrap_or(smithay::utils::Transform::Normal);
        let (oriented_x, oriented_y) = match transform {
            smithay::utils::Transform::Normal => (x, y),
            smithay::utils::Transform::_90 => (1.0 - y, x),
            smithay::utils::Transform::_180 => (1.0 - x, 1.0 - y),
            smithay::utils::Transform::_270 => (y, 1.0 - x),
            smithay::utils::Transform::Flipped => (1.0 - x, y),
            smithay::utils::Transform::Flipped90 => (y, x),
            smithay::utils::Transform::Flipped180 => (x, 1.0 - y),
            smithay::utils::Transform::Flipped270 => (1.0 - y, 1.0 - x),
        };
        let center_x = (oriented_x.clamp(0.0, 1.0) * f64::from(width)).round() as i32;
        let center_y = (oriented_y.clamp(0.0, 1.0) * f64::from(height)).round() as i32;
        if let Some(element) = self.desktop_artwork_cache.render_element(
            &key,
            (
                f64::from(center_x - size / 2),
                f64::from(center_y - size / 2),
            ),
            (size, size),
            scale,
            smithay::backend::renderer::element::Kind::Unspecified,
        ) {
            elements.insert(0, element.into());
        }
        Ok(())
    }
}
