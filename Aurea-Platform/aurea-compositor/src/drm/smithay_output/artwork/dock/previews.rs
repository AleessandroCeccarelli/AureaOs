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

        const CARD_HEIGHT: f32 = 142.0;
        const GAP: f32 = 10.0;
        const PADDING: f32 = 12.0;
        const HEADER: f32 = 34.0;
        let output_width = logical_output.0;
        let output_height = logical_output.1;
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
        let Some(layout) =
            aurea_desktop_api::desktop::DockPreviewPanelLayout::for_output(
                logical_output,
                dock.surface.y,
                anchor_x,
                visible_ids.len(),
            )
        else {
            self.clear_dock_preview_artwork();
            return Ok(());
        };
        let visible_count = layout.cards.len();
        if visible_count == 0 {
            self.clear_dock_preview_artwork();
            return Ok(());
        }
        let columns = visible_count;
        let card_width = layout.cards[0].width;
        let panel_x = layout.panel.x;
        let panel_y = layout.panel.y;
        let panel_width = layout.panel.width;
        let panel_height = layout.panel.height;
        let snapshots =
            scene.dock_window_preview_snapshots(&visible_ids[..visible_count], 256, 160);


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
