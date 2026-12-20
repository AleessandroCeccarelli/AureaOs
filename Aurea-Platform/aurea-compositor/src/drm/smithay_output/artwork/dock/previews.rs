// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Grouped Dock window-preview artwork and cache lifecycle.

use super::*;

mod cards;
mod panel;

pub(super) struct DockPreviewRenderContext<'a, 'scene> {
    pub(super) scene: &'a RenderScene<'scene>,
    pub(super) dock: aurea_desktop_api::desktop::DockPresentation,
    pub(super) scheme: ColorScheme,
    pub(super) logical_output: (f32, f32),
    pub(super) scale: f64,
    pub(super) running_app_ids: &'a [String],
}

struct DockPreviewPanelContext<'a> {
    scheme: ColorScheme,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    motion_scale: f32,
    scale: f64,
    surface_rgb: [u8; 3],
    border_rgb: [u8; 3],
    surface_opacity: f32,
    motion_opacity: f32,
    text_rgb: [u8; 3],
    header_label: &'a str,
}

struct DockPreviewCardsContext<'a> {
    preview: &'a aurea_desktop_api::desktop::DockPreviewSnapshot,
    surface_rgba: [u8; 4],
    border_rgba: [u8; 4],
    text_rgb: [u8; 3],
    visible_ids: &'a [u64],
    snapshots: &'a [(u64, u64, crate::render::shm_buffer::ShmBufferSnapshot)],
    card_layout: &'a [aurea_desktop_api::desktop::DockPresentationRect],
    panel_layout: aurea_desktop_api::desktop::DockPresentationRect,
    layout_scale: f32,
    panel_x: f32,
    panel_y: f32,
    motion_scale: f32,
    motion_opacity: f32,
    scale: f64,
    scheme: ColorScheme,
    theme_revision: u64,
}

impl SmithayDrmOutput {
    fn clear_dock_preview_artwork(&mut self) {
        self.desktop_artwork_cache
            .retain_asset_keys("system:dock-preview-window", &[]);
        self.desktop_artwork_cache
            .retain_asset_keys("system:dock-preview-panel", &[]);
        self.desktop_artwork_cache
            .retain_asset_keys("system:dock-preview-panel-shadow", &[]);
        self.desktop_artwork_cache
            .retain_asset_keys("system:dock-preview-card-shadow", &[]);
        self.desktop_artwork_snapshots.retain(|key, _| {
            key.asset_id != "system:dock-preview-window"
                && key.asset_id != "system:dock-preview-panel"
                && key.asset_id != "system:dock-preview-panel-shadow"
                && key.asset_id != "system:dock-preview-card-shadow"
        });
    }

    pub(super) fn prepare_dock_previews(
        &mut self,
        renderer: &mut GlesRenderer,
        elements: &mut Vec<AureaGlesRenderElement>,
        context: DockPreviewRenderContext<'_, '_>,
    ) -> Result<(), String> {
        let DockPreviewRenderContext {
            scene,
            dock,
            scheme,
            logical_output,
            scale,
            running_app_ids,
        } = context;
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
        )
        .ok_or_else(|| "Dock preview transition progress is invalid".to_owned())?;
        let window_ids = preview
            .windows
            .iter()
            .map(|window| window.window_id)
            .collect::<Vec<_>>();
        let visible_ids = scene.dock_preview_window_ids(&window_ids);

        let output_width = logical_output.0;
        let anchor_x = running_app_ids
            .iter()
            .position(|app_id| app_id == &preview.app_id)
            .and_then(|index| {
                dock.running_application_icon_rect(
                    index,
                    running_app_ids.len(),
                    scene.dock_running_apps_scroll_offset(),
                )
            })
            .map(|rect| rect.x + rect.width / 2.0)
            .unwrap_or(output_width / 2.0);
        let Some(layout) = aurea_desktop_api::desktop::DockPreviewPanelLayout::for_output(
            logical_output,
            dock.surface.y,
            anchor_x,
            visible_ids.len(),
        ) else {
            self.clear_dock_preview_artwork();
            return Ok(());
        };
        let visible_count = layout.cards.len();
        if visible_count == 0 {
            self.clear_dock_preview_artwork();
            return Ok(());
        }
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
        let panel_motion = motion
            .apply_bottom_anchored(layout.panel, anchor_x)
            .ok_or_else(|| "Dock preview panel transform is invalid".to_owned())?;
        let panel_key = self.render_dock_preview_panel(
            renderer,
            elements,
            DockPreviewPanelContext {
                scheme,
                x: panel_motion.x,
                y: panel_motion.y,
                width: layout.panel.width,
                height: layout.panel.height,
                motion_scale: motion.scale,
                scale,
                surface_rgb,
                border_rgb,
                surface_opacity,
                motion_opacity: motion.opacity,
                text_rgb: dock.text_rgb,
                header_label: &open_windows_label,
            },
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
            DockPreviewCardsContext {
                preview,
                surface_rgba: surface,
                border_rgba: border,
                text_rgb: dock.text_rgb,
                visible_ids: &visible_ids,
                snapshots: &snapshots,
                card_layout: &layout.cards,
                panel_layout: layout.panel,
                layout_scale: layout.scale,
                panel_x: panel_motion.x,
                panel_y: panel_motion.y,
                motion_scale: motion.scale,
                motion_opacity: motion.opacity,
                scale,
                scheme,
                theme_revision,
            },
        )?;
        self.desktop_artwork_cache
            .retain_asset_keys("system:dock-preview-window", &retained_keys);
        let retained_card_shadows = retained_keys
            .iter()
            .filter(|key| key.asset_id == "system:dock-preview-card-shadow")
            .copied()
            .collect::<Vec<_>>();
        self.desktop_artwork_cache
            .retain_asset_keys("system:dock-preview-card-shadow", &retained_card_shadows);
        self.desktop_artwork_cache
            .retain_asset_keys("system:dock-preview-panel", &[panel_key]);
        self.desktop_artwork_snapshots.retain(|key, _| {
            (key.asset_id != "system:dock-preview-window"
                && key.asset_id != "system:dock-preview-panel"
                && key.asset_id != "system:dock-preview-panel-shadow"
                && key.asset_id != "system:dock-preview-card-shadow")
                || retained_keys.contains(key)
                || key == &panel_key
                || key == &shadow_key
        });
        Ok(())
    }
}
