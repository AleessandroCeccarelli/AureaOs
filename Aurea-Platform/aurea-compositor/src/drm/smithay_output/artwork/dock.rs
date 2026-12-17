// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dock-specific GLES artwork presentation.

use aurea_desktop_api::appearance::ColorScheme;

use super::*;

mod application_icons;
mod previews;
mod surface;
mod system_area;

impl SmithayDrmOutput {
    /// Composes the neutral floating Dock plate above windows and below the pointer.
    ///
    /// The plate is rasterized into a small renderer-owned RGBA snapshot and
    /// uploaded through the existing GLES artwork cache. Its geometry remains
    /// output-local and is scaled using the active output's effective scale.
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
            dock,
            scale,
            offset_y,
            motion_alpha,
            surface_rgb,
            border_rgb,
            surface_opacity,
            scheme,
        )?;
        let running_app_ids = self.prepare_dock_application_icons(
            renderer, scene, elements, dock, scale, offset_y, motion_alpha,
        )?;
        self.prepare_dock_system_area(
            renderer, scene, elements, dock, scale, offset_y, motion_alpha,
        )?;
        self.prepare_dock_previews(
            renderer,
            scene,
            elements,
            dock,
            scheme,
            logical_output,
            scale,
            &running_app_ids,
            surface_rgb,
            border_rgb,
            surface_opacity,
        )?;
        Ok(())
    }
}