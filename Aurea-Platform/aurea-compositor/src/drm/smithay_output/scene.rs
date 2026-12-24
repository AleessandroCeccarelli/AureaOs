// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared GLES scene-element preparation for output presentation and capture.

use aurea_desktop_api::display::DisplayColorAdjustment;
use smithay::{
    backend::renderer::gles::GlesRenderer,
    utils::{Physical, Size},
};

use crate::{
    gles::native_cursor::GlesNativeCursorTexture, render::RenderScene, renderer::RenderTarget,
};

use super::{AureaGlesRenderElement, SmithayDrmOutput};

impl SmithayDrmOutput {
    /// Prepares the complete ordered GLES scene without submitting it to KMS.
    ///
    /// The returned elements are renderer-local and must be consumed on the
    /// same renderer/context owner. Presentation and a future capture-owned
    /// offscreen target can reuse this exact list without duplicating shell,
    /// cursor, wallpaper or color-layer ordering.
    #[expect(
        clippy::too_many_arguments,
        reason = "The renderer needs distinct output geometry, target and color-adjustment inputs; keeping this boundary explicit avoids hidden state and preserves renderer ownership."
    )]
    pub(super) fn prepare_scene_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        scale: f64,
        output_origin: (i32, i32),
        target: &RenderTarget,
        output_size: (u32, u32),
        color_adjustment: DisplayColorAdjustment,
    ) -> Result<(Vec<AureaGlesRenderElement>, bool), String> {
        // Smithay DrmCompositor expects render elements front-to-back.
        // Application surfaces therefore precede the wallpaper so the
        // wallpaper remains the bottom-most desktop layer.
        let transition_offset = scene.workspace_transition_offset(output_size.0);
        let mut elements = scene
            .render_elements(renderer, scale, output_origin, transition_offset)
            .into_iter()
            .map(Into::into)
            .collect::<Vec<AureaGlesRenderElement>>();

        // Window elevation sits immediately behind client surface trees. The
        // cache is output-local and reuses rasterized recipes across frames.
        let shadow_elements = self
            .window_shadow_cache
            .render_elements(renderer, scene, output_origin, scale)
            .map_err(|error| format!("AureaOS window shadow composition failed: {error}"))?;
        elements.extend(shadow_elements.into_iter().map(Into::into));

        let mut wallpaper_element_present = false;
        if let Some(wallpaper) = scene.desktop().wallpaper() {
            self.wallpaper_cache
                .prepare(renderer, wallpaper)
                .map_err(|error| format!("AureaOS wallpaper preparation failed: {error}"))?;
            if let Some(element) = self.wallpaper_cache.render_element(
                output_size,
                scale,
                wallpaper.fit_mode(),
                transition_offset,
            ) {
                elements.push(element.into());
                wallpaper_element_present = true;
            }
        } else {
            self.wallpaper_cache.clear();
        }

        self.prepare_desktop_artwork(renderer, scene, target, transition_offset, &mut elements)?;
        // Dock Peek isolates one window for inspection. Keep the Dock itself
        // (including its preview cards), but suppress unrelated desktop
        // surfaces so launchers, panels and transition chrome cannot cover it.
        self.prepare_dock_artwork(renderer, scene, target, &mut elements)?;
        if scene.dock_peek_window_id().is_none() {
            self.prepare_launcher_artwork(renderer, scene, target, &mut elements)?;
            self.prepare_context_menu_artwork(renderer, scene, target, &mut elements)?;

            // Capture only the scene layers prepared behind Quick Settings.
            // The native cursor and all later foreground overlays have not
            // entered this list yet; the panel itself is inserted afterwards.
            let quick_settings = scene.dock_quick_settings_presentation();
            if quick_settings.visible
                && !scene.reduced_transparency()
                && self.backdrop_manager.programs().is_some()
            {
                let physical_size = Size::<i32, Physical>::from((
                    i32::try_from(output_size.0).map_err(|_| "Output width exceeds GLES bounds")?,
                    i32::try_from(output_size.1)
                        .map_err(|_| "Output height exceeds GLES bounds")?,
                ));
                match self.capture_backdrop(
                    renderer,
                    &elements,
                    physical_size,
                    scale,
                    scene.desktop().surface().background_color().into(),
                ) {
                    Ok(()) => {
                        // Processing waits until the animated panel geometry and
                        // canonical corner radius are resolved in panel composition.
                    }
                    Err(error) => {
                        eprintln!(
                            "AureaOS graphics: Quick Settings backdrop capture failed; using opaque fallback: {error}"
                        );
                    }
                }
            }

            self.prepare_active_panel_artwork(renderer, scene, target, &mut elements)?;
            self.prepare_touchscreen_calibration_artwork(
                renderer,
                scene,
                target,
                output_origin,
                &mut elements,
            )?;
            self.prepare_snap_assist_artwork(
                renderer,
                scene,
                target,
                output_origin,
                &mut elements,
            )?;
            self.prepare_workspace_transition(renderer, scene, target, &mut elements)?;
            self.prepare_workspace_osd(renderer, scene, target, &mut elements)?;

            // Drag previews sit above application surfaces and desktop chrome
            // but below the native cursor.
            let preview_elements = self
                .drag_preview_cache
                .render_elements(renderer, scene, output_origin, scale)
                .map_err(|error| format!("AureaOS drag-preview composition failed: {error}"))?;
            for element in preview_elements.into_iter().rev() {
                elements.insert(0, element.into());
            }

            self.prepare_snap_bar_artwork(renderer, scene, target, output_origin, &mut elements)?;

            let snap_assist_elements = self
                .drag_preview_cache
                .render_snap_assist_elements(renderer, scene, output_origin, scale)
                .map_err(|error| format!("AureaOS Snap Assist composition failed: {error}"))?;
            for element in snap_assist_elements.into_iter().rev() {
                elements.insert(0, element.into());
            }

            // Tab strips belong to the normal multi-window presentation.
            let tab_elements = self
                .tab_strip_cache
                .render_elements(renderer, scene, output_origin, scale)
                .map_err(|error| format!("AureaOS tab-strip composition failed: {error}"))?;
            for element in tab_elements.into_iter().rev() {
                elements.insert(0, element.into());
            }
        }

        // Shared window captions sit above client content and tab strips,
        // while the native pointer remains the final topmost element.
        let chrome_elements = self
            .window_chrome_cache
            .render_elements(renderer, scene, output_origin, scale)
            .map_err(|error| format!("AureaOS window-caption composition failed: {error}"))?;
        for element in chrome_elements.into_iter().rev() {
            elements.insert(0, element.into());
        }

        // Keyboard focus is a separate compositor-owned layer: it never follows
        // pointer hover, Dock previews or a merely raised floating window.
        let focus_elements = self
            .window_focus_manager
            .render_elements(
                renderer,
                scene.keyboard_focus(),
                scene.context_menu_theme(),
                output_origin,
                output_size,
                scale,
                scene.window_style().focus,
            )
            .map_err(|error| format!("AureaOS focused-window composition failed: {error}"))?;
        for element in focus_elements.into_iter().rev() {
            elements.insert(0, element.into());
        }

        // A temporary Peek must not display the focused app's global menu bar.
        if scene.dock_peek_window_id().is_none() {
            self.prepare_application_menu_artwork(renderer, scene, target, &mut elements)?;
        }

        // System notifications and the OSD sit above every window and menu,
        // below only the pointer.
        self.prepare_notification_artwork(
            renderer,
            scene,
            scale,
            (output_size.0 as f32, output_size.1 as f32),
            &mut elements,
        )?;

        // Named Wayland cursor icons are compositor-owned assets. The GLES
        // presenter keeps a renderer-local fallback while a bounded worker reads
        // and decodes the selected Light/Dark Xcursor theme off the render thread.
        if scene.native_cursor_asset().is_some() && self.native_cursor_texture.is_none() {
            self.native_cursor_texture =
                Some(GlesNativeCursorTexture::new(renderer).map_err(|error| {
                    format!("AureaOS native cursor preparation failed: {error}")
                })?);
        }
        // Keep the cursor cache informed even when the pointer changes to a
        // hidden/client surface. Its active animation key must be cleared or
        // the event loop will continue scheduling frames for an invisible cursor.
        if let Some(cursor) = self
            .native_cursor_texture
            .as_mut()
            .and_then(|texture| texture.render_element(renderer, scene, target))
        {
            elements.insert(0, cursor.into());
        }

        if wallpaper_element_present && !self.first_wallpaper_scene_logged {
            eprintln!(
                "AureaOS graphics: wallpaper element included in first Smithay scene; output={}x{} total_elements={} mapped_toplevels={} named_cursor={}",
                output_size.0,
                output_size.1,
                elements.len(),
                scene.len(),
                scene.native_cursor_asset().is_some()
            );
            self.first_wallpaper_scene_logged = true;
        }

        self.prepare_display_color_overlay(renderer, target, color_adjustment, &mut elements)?;
        Ok((elements, wallpaper_element_present))
    }
}
