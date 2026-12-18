// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Grouped Dock window-preview artwork and cache lifecycle.

use super::*;

mod cards;
mod panel;

impl SmithayDrmOutput {
    fn clear_dock_preview_artwork(&mut self) {
        self.desktop_artwork_cache
            .retain_asset_keys("system:dock-preview-window", &[]);
        self.desktop_artwork_cache
            .retain_asset_keys("system:dock-preview-panel", &[]);
        self.desktop_artwork_cache
            .retain_asset_keys("system:dock-preview-panel-shadow", &[]);
        self.desktop_artwork_snapshots.retain(|key, _| {
            key.asset_id != "system:dock-preview-window"
                && key.asset_id != "system:dock-preview-panel"
                && key.asset_id != "system:dock-preview-panel-shadow"
        });
    }

    pub(super) fn prepare_dock_previews(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        elements: &mut Vec<AureaGlesRenderElement>,
        dock: aurea_desktop_api::desktop::DockPresentation,
        scheme: ColorScheme,
        logical_output: (f32, f32),
        scale: f64,
        running_app_ids: &[String],
    ) -> Result<(), String> {
        // Do not let previews inherit Dock-specific tint/opacity. All floating
        // panels use the same theme-aware Acrylic recipe and opaque fallback.
        let (surface, border) =
            floating_panel_material(scene.context_menu_theme(), scene.reduced_transparency());
        let surface_rgb = [surface[0], surface[1], surface[2]];
        let border_rgb = [border[0], border[1], border[2]];
        let surface_opacity = f32::from(surface[3]) / 255.0;

        // Render one stable card for every visible requested window. SHM
        // thumbnails are optional: DMA-BUF-only clients keep their real title
        // card and hit target until a safe thumbnail import path is available.
        let Some(preview_presentation) = scene.dock_previews() else {
            self.clear_dock_preview_artwork();
            return Ok(());
        };
        let preview = &preview_presentation.snapshot;
        let motion = aurea_desktop_api::desktop::DockFloatingPanelTransform::from_progress(
            preview_presentation.progress,
        ).ok_or_else(|| "Dock preview transition progress is invalid".to_owned())?;
        let window_ids = preview
            .windows
            .iter()
            .map(|window| window.window_id)
            .collect::<Vec<_>>();
        let visible_ids = scene.dock_preview_window_ids(&window_ids);

        const CARD_WIDTH: f32 = 208.0;
        const CARD_HEIGHT: f32 = 142.0;
        const GAP: f32 = 10.0;
        const PADDING: f32 = 12.0;
        const HEADER: f32 = 34.0;
        const EDGE: f32 = 12.0;
        const PANEL_GAP: f32 = 12.0;
        const MAX_CARDS: usize = 8;
        let output_width = logical_output.0;
        let output_height = logical_output.1;
        let available_width = output_width - EDGE * 2.0 - PADDING * 2.0;
        let card_width = CARD_WIDTH.min(available_width);
        if card_width < 120.0 {
            self.clear_dock_preview_artwork();
            return Ok(());
        }

        // Adapt the number of visible cards to the actual vertical space.
        // On short displays the panel uses fewer rows instead of being
        // discarded because a tall multi-row layout would cross the screen.
        let max_columns = (((available_width + GAP) / (card_width + GAP)).floor() as usize)
            .max(1);
        let available_panel_height = dock.surface.y - PANEL_GAP - EDGE;
        let available_card_height =
            available_panel_height - PADDING * 2.0 - HEADER;
        let max_rows = if available_card_height >= CARD_HEIGHT {
            (((available_card_height + GAP) / (CARD_HEIGHT + GAP)).floor() as usize).max(1)
        } else {
            0
        };
        let columns = max_columns.min(visible_ids.len()).min(MAX_CARDS);
        let visible_count = visible_ids
            .len()
            .min(MAX_CARDS)
            .min(columns.saturating_mul(max_rows));
        if visible_count == 0 {
            self.clear_dock_preview_artwork();
            return Ok(());
        }
        let columns = columns.min(visible_count);
        let rows = visible_count.div_ceil(columns);
        // Only the cards actually rendered need thumbnail extraction.
        let snapshots =
            scene.dock_window_preview_snapshots(&visible_ids[..visible_count], 256, 160);
        let panel_width =
            PADDING * 2.0 + columns as f32 * card_width + columns.saturating_sub(1) as f32 * GAP;
        let panel_height = PADDING * 2.0
            + HEADER
            + rows as f32 * CARD_HEIGHT
            + rows.saturating_sub(1) as f32 * GAP;
        let anchor_x = running_app_ids
            .iter()
            .position(|app_id| app_id == &preview.app_id)
            .and_then(|index| dock.running_application_icon_rect(
                index,
                running_app_ids.len(),
                scene.dock_running_apps_scroll_offset(),
            ))
            .map(|rect| rect.x + rect.width / 2.0)
            .unwrap_or(output_width / 2.0);
        let panel_x = (anchor_x - panel_width / 2.0)
            .clamp(EDGE, (output_width - EDGE - panel_width).max(EDGE));
        let panel_y = dock.surface.y - PANEL_GAP - panel_height;
        if panel_y < EDGE || panel_y + panel_height > output_height {
            self.clear_dock_preview_artwork();
            return Ok(());
        }

        let theme_revision = match scheme {
            ColorScheme::Light => 1_u64 << 60,
            ColorScheme::Dark => 0,
        };
        // The panel renders at most eight cards, but the group can contain
        // more live windows. Keep the header count truthful even when the
        // compact preview layout cannot show every card at once.
        let open_windows_label = format!(
            "{} · {}",
            visible_ids.len(),
            aurea_human_interfaces::localization::SettingsText::OpenWindows.resolve(scene.locale())
        );
        let panel_motion = motion.apply_bottom_anchored(
            aurea_desktop_api::desktop::DockPresentationRect {
                x: panel_x, y: panel_y, width: panel_width, height: panel_height,
            },
            anchor_x,
        ).ok_or_else(|| "Dock preview panel transform is invalid".to_owned())?;
        let panel_key = self.render_dock_preview_panel(
            renderer,
            elements,
            scheme,
            panel_motion.x,
            panel_motion.y,
            panel_motion.width,
            panel_motion.height,
            scale,
            surface_rgb,
            border_rgb,
            surface_opacity,
            motion.opacity,
            dock.text_rgb,
            &open_windows_label,
        )?;
        let shadow_key = DesktopIconTextureKey {
            asset_id: "system:dock-preview-panel-shadow",
            revision: panel_key.revision ^ 0x5052_4556_4945_5753,
            pixel_size: panel_key.pixel_size + 96,
        };
        self.desktop_artwork_cache
            .retain_asset_keys("system:dock-preview-panel-shadow", &[shadow_key]);
        let retained_keys = self.render_dock_preview_cards(
            renderer,
            elements,
            preview,
            surface,
            border,
            dock.text_rgb,
            &visible_ids,
            &snapshots,
            visible_count,
            columns,
            card_width,
            panel_motion.x,
            panel_motion.y,
            motion.scale,
            motion.opacity,
            scale,
            scheme,
            theme_revision,
        )?;
        self.desktop_artwork_cache
            .retain_asset_keys("system:dock-preview-window", &retained_keys);
        self.desktop_artwork_cache
            .retain_asset_keys("system:dock-preview-panel", &[panel_key]);
        self.desktop_artwork_snapshots.retain(|key, _| {
            (key.asset_id != "system:dock-preview-window"
                && key.asset_id != "system:dock-preview-panel"
                && key.asset_id != "system:dock-preview-panel-shadow")
                || retained_keys.contains(key)
                || key == &panel_key
                || key == &shadow_key
        });
        Ok(())
    }
}
