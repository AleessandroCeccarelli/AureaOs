// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Presentation of the notification center (Win+N) on the right edge.

use std::collections::hash_map::Entry;

use aurea_desktop_api::desktop_interaction::notification_center_layout::{
    close_rect, panel_rect, row_rect, visible_rows,
};
use aurea_human_interfaces::SymbolName;

use super::notifications::Pass;
use super::*;

fn mix(seed: u64, value: u64) -> u64 {
    seed.wrapping_mul(1_099_511_628_211) ^ value
}

fn hash_text(seed: u64, text: &str) -> u64 {
    text.bytes()
        .fold(seed, |hash, byte| mix(hash, u64::from(byte)))
}

impl SmithayDrmOutput {
    pub(in crate::drm::smithay_output) fn prepare_notification_center(
        &mut self,
        pass: &mut Pass<'_>,
        scene: &RenderScene<'_>,
        output_size: (f32, f32),
    ) -> Result<(), String> {
        let center = scene.notification_center();
        if !center.open {
            return Ok(());
        }
        let Some(panel) = panel_rect(output_size) else {
            return Ok(());
        };
        let theme = pass.theme;
        let raster_scale = aurea_panel_raster::output_raster_scale(pass.scale);
        let (fill, border) =
            snapshots::resolve_notification_material(theme, scene.reduced_transparency());
        self.push_panel(pass, panel, fill, border)?;

        let mut hash = hash_text(0xcbf2_9ce4_8422_2325, scene.locale().language_tag());
        hash = mix(hash, theme as u64);
        hash = mix(hash, raster_scale as u64);
        hash = mix(
            hash,
            u64::from(panel.width as u32) << 16 | u64::from(panel.height as u32),
        );
        for entry in &center.entries {
            hash = hash_text(hash, &entry.title);
            hash = hash_text(hash, entry.body.as_deref().unwrap_or(""));
            hash = hash_text(hash, entry.app_name.as_deref().unwrap_or(""));
            hash = mix(hash, entry.urgency as u64);
        }
        let key = DesktopIconTextureKey {
            asset_id: "system:aurea-notification-center-content",
            revision: hash,
            pixel_size: (panel.width * raster_scale as f32) as u32,
        };
        if let Entry::Vacant(slot) = self.desktop_artwork_snapshots.entry(key) {
            slot.insert(Some(snapshots::notification_center_content_snapshot(
                theme,
                scene.locale(),
                raster_scale,
                panel,
                center,
            )?));
        }
        self.push_cached(pass, key, panel, 1.0)?;
        for index in 0..center.entries.len().min(visible_rows(panel)) {
            let close = close_rect(row_rect(panel, index));
            self.push_symbol(pass, SymbolName::WindowClose, close, 0.6, theme, 1.0)?;
        }
        Ok(())
    }
}
