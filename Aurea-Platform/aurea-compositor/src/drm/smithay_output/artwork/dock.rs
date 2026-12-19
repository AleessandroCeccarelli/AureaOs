// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dock-specific GLES artwork presentation.

use aurea_desktop_api::appearance::ColorScheme;

use super::*;

mod application_icons;

#[derive(Clone, Copy)]
struct DockArtworkMotion {
    scale: f64,
    offset_y: f64,
    alpha: f32,
}
mod previews;
mod surface;
mod system_area;

impl SmithayDrmOutput {
    /// Coordinates the Dock artwork modules for one immutable render snapshot.
    pub(in crate::drm::smithay_output) fn prepare_dock_artwork(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        target: &RenderTarget,
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        let Some(dock) = scene.dock() else {
            return Ok(());
        };
        let surface_rgb = dock.surface_rgb;
        let border_rgb = dock.border_rgb;
        let surface_opacity = dock.surface_opacity;
        let scheme = match scene.context_menu_theme() {
            DesktopTheme::Light => ColorScheme::Light,
            DesktopTheme::Dark => ColorScheme::Dark,
        };
        let motion = scene.dock_motion();
        if !motion.visible {
            return Ok(());
        }
        let motion_alpha = motion.progress.clamp(0.0, 1.0);
        let offset_y = f64::from(motion.offset_y);
        let scale = target.effective_scale();
        let artwork_motion = DockArtworkMotion {
            scale,
            offset_y,
            alpha: motion_alpha,
        };
        let logical_output = (
            target.width() as f32 / scale as f32,
            target.height() as f32 / scale as f32,
        );
        if !dock.visible || !dock.is_valid(logical_output) {
            return Ok(());
        }

        self.prepare_dock_surface(
            renderer,
            elements,
            surface::DockSurfaceRenderContext {
                dock,
                scale,
                offset_y,
                motion_alpha,
                surface_rgb,
                border_rgb,
                surface_opacity,
                scheme,
            },
        )?;
        let running_app_ids = self.prepare_dock_application_icons(
            renderer,
            scene,
            elements,
            dock,
            artwork_motion,
        )?;
        self.prepare_dock_system_area(
            renderer,
            scene,
            elements,
            dock,
            artwork_motion,
        )?;
        self.prepare_dock_previews(
            renderer,
            elements,
            previews::DockPreviewRenderContext {
                scene,
                dock,
                scheme,
                logical_output,
                scale,
                running_app_ids: &running_app_ids,
            },
        )?;
        Ok(())
    }
}
