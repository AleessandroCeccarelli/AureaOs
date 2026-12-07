// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Smithay-owned GLES2/GBM/KMS output composition.
//!
//! This is the replacement boundary for AureaOS-owned framebuffer pools,
//! OpenGL ES scanout images, CPU readback and custom page-flip bookkeeping.
//! Smithay owns the GBM swapchain, framebuffer export, plane assignment,
//! damage tracking and KMS submission lifecycle.

mod artwork;
mod modeset;

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use aurea_desktop_api::display::DisplayColorAdjustment;

use smithay::{
    backend::{
        allocator::{
            Fourcc,
            gbm::{GbmAllocator, GbmBufferFlags},
        },
        drm::{
            DrmDeviceFd, DrmNode, DrmSurface,
            compositor::{DrmCompositor, FrameFlags, PrimaryPlaneElement},
            exporter::gbm::GbmFramebufferExporter,
        },
        renderer::{
            element::{
                render_elements, surface::WaylandSurfaceRenderElement,
                texture::TextureRenderElement,
            },
            gles::{GlesRenderer, GlesTexture},
        },
    },
    output::Output,
    utils::{Buffer, Size},
};

use crate::{
    desktop::DesktopIconTextureKey,
    gles::{
        GlesBackend, desktop_artwork::GlesDesktopArtworkCache,
        drag_preview::GlesDragPreviewCache, tab_strip::GlesTabStripCache,
        native_cursor::GlesNativeCursorTexture, wallpaper::GlesWallpaperTextureCache, window_chrome::GlesWindowChromeCache,
    },
    render::{RenderScene, shm_buffer::ShmBufferSnapshot},
    renderer::RenderTarget,
};

render_elements! {
    AureaGlesRenderElement<=GlesRenderer>;
    Wallpaper=TextureRenderElement<GlesTexture>,
    DragPreview=TextureRenderElement<GlesTexture>,
    TabStrip=TextureRenderElement<GlesTexture>,
    WindowChrome=TextureRenderElement<GlesTexture>,
    Surface=WaylandSurfaceRenderElement<GlesRenderer>,
}

/// Smithay's native per-output DRM compositor type used by AureaOS.
pub type NativeDrmCompositor =
    DrmCompositor<GbmAllocator<DrmDeviceFd>, GbmFramebufferExporter<DrmDeviceFd>, (), DrmDeviceFd>;

/// A single physical output driven by Smithay's GLES/GBM/KMS pipeline.
pub struct SmithayDrmOutput {
    compositor: NativeDrmCompositor,
    wallpaper_cache: GlesWallpaperTextureCache,
    desktop_artwork_cache: GlesDesktopArtworkCache,
    drag_preview_cache: GlesDragPreviewCache,
    tab_strip_cache: GlesTabStripCache,
    window_chrome_cache: GlesWindowChromeCache,
    native_cursor_texture: Option<GlesNativeCursorTexture>,
    desktop_artwork_snapshots: HashMap<DesktopIconTextureKey, Option<ShmBufferSnapshot>>,
    mode_transition: modeset::KmsModeTransition,
    /// True only after queue_frame accepted a frame awaiting its CRTC VBlank.
    frame_pending: bool,
    frame_pending_since: Option<Instant>,
    first_wallpaper_scene_logged: bool,
    first_empty_frame_logged: bool,
    first_frame_queued_logged: bool,
}

impl SmithayDrmOutput {
    /// Creates the native Smithay compositor for an already-selected DRM surface.
    ///
    /// The same DRM node is used for GBM allocation, EGL rendering and KMS
    /// presentation. Cross-device rendering is intentionally left to a later
    /// Smithay multigpu integration; it is not emulated with CPU readback.
    pub fn new(
        output: &Output,
        surface: DrmSurface,
        node: DrmNode,
        cursor_size: Size<u32, Buffer>,
        gles: &GlesBackend,
        native_modes: Vec<(
            crate::drm::output::DrmModeInfo,
            smithay::reexports::drm::control::Mode,
        )>,
    ) -> Result<Self, String> {
        // The allocator/exporter must use the exact GBM device backing the
        // EGL display, not a second GBM instance opened on the same DRM fd.
        let gbm = gles.gbm_device().clone();
        let allocator = GbmAllocator::new(
            gbm.clone(),
            GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT,
        );
        let exporter = GbmFramebufferExporter::new(gbm.clone(), Some(node));
        let renderer_formats = gles.display().dmabuf_render_formats().iter().copied();

        let compositor = DrmCompositor::new(
            output,
            surface,
            None,
            allocator,
            exporter,
            [Fourcc::Argb8888, Fourcc::Xrgb8888],
            renderer_formats,
            cursor_size,
            Some(gbm),
        )
        .map_err(|error| format!("Smithay DRM compositor initialization failed: {error}"))?;

        let mut output = Self {
            compositor,
            wallpaper_cache: GlesWallpaperTextureCache::default(),
            desktop_artwork_cache: GlesDesktopArtworkCache::default(),
            drag_preview_cache: GlesDragPreviewCache::default(),
            tab_strip_cache: GlesTabStripCache::default(),
            window_chrome_cache: GlesWindowChromeCache::default(),
            native_cursor_texture: None,
            desktop_artwork_snapshots: HashMap::new(),
            mode_transition: modeset::KmsModeTransition::new(native_modes),
            frame_pending: false,
            frame_pending_since: None,
            first_wallpaper_scene_logged: false,
            first_empty_frame_logged: false,
            first_frame_queued_logged: false,
        };
        output.preload_static_desktop_artwork();
        Ok(output)
    }

    /// Renders the current Wayland surface trees over the captured desktop color.
    ///
    /// The desktop background and decoded wallpaper come from the immutable
    /// frame snapshot, keeping the visual state and rendered frame consistent.
    /// Wallpaper is submitted as the bottom-most GLES texture element.
    /// Compositor-owned desktop icons, panels, previews, transitions, the
    /// workspace OSD and native cursor are composed above it in scene order.
    pub fn render_wayland_surfaces(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        scale: f64,
        output_origin: (i32, i32),
        target: &RenderTarget,
        color_adjustment: DisplayColorAdjustment,
    ) -> Result<bool, String> {
        let (width, height) = self.compositor.current_mode().size();
        let output_size = (u32::from(width), u32::from(height));

        // Smithay DrmCompositor expects render elements front-to-back.
        // Application surfaces therefore precede the wallpaper so the
        // wallpaper remains the bottom-most desktop layer.
        let transition_offset = scene.workspace_transition_offset(output_size.0);
        let mut elements = scene
            .render_elements(renderer, scale, output_origin, transition_offset)
            .into_iter()
            .map(Into::into)
            .collect::<Vec<AureaGlesRenderElement>>();

        self.prepare_desktop_artwork(renderer, scene, target, transition_offset, &mut elements)?;
        self.prepare_launcher_artwork(renderer, scene, target, &mut elements)?;
        self.prepare_dock_artwork(renderer, scene, target, &mut elements)?;
        self.prepare_context_menu_artwork(renderer, scene, target, &mut elements)?;
        self.prepare_active_panel_artwork(renderer, scene, target, &mut elements)?;
        self.prepare_workspace_transition(renderer, scene, target, &mut elements)?;
        self.prepare_workspace_osd(renderer, scene, target, &mut elements)?;

        // Drag previews sit above application surfaces and desktop chrome but
        // below the native cursor, using the same output scale as the scene.
        let preview_elements = self
            .drag_preview_cache
            .render_elements(renderer, scene, output_origin, scale)
            .map_err(|error| format!("AureaOS drag-preview composition failed: {error}"))?;
        for element in preview_elements.into_iter().rev() {
            elements.insert(0, element.into());
        }

        // Tab strips are compositor chrome: keep them above application
        // buffers and drag previews, but below the native pointer image.
        let tab_elements = self.tab_strip_cache
            .render_elements(renderer, scene, output_origin, scale)
            .map_err(|error| format!("AureaOS tab-strip composition failed: {error}"))?;
        for element in tab_elements.into_iter().rev() {
            elements.insert(0, element.into());
        }

        // Shared window captions sit above client content and tab strips,
        // while the native pointer remains the final topmost element.
        let chrome_elements = self.window_chrome_cache
            .render_elements(renderer, scene, output_origin, scale)
            .map_err(|error| format!("AureaOS window-caption composition failed: {error}"))?;
        for element in chrome_elements.into_iter().rev() {
            elements.insert(0, element.into());
        }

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

        let clear_color = scene.desktop().surface().background_color();
        let frame = self
            .compositor
            .render_frame::<_, _>(renderer, &elements, clear_color, FrameFlags::DEFAULT)
            .map_err(|error| format!("Smithay GLES output rendering failed: {error}"))?;

        if frame.is_empty {
            if !self.first_empty_frame_logged {
                eprintln!(
                    "AureaOS graphics: Smithay produced an empty frame; no KMS submission occurred; output={}x{} scene_elements={} mapped_toplevels={} wallpaper_element={} named_cursor={} staged_mode={}",
                    output_size.0,
                    output_size.1,
                    elements.len(),
                    scene.len(),
                    wallpaper_element_present,
                    scene.native_cursor_asset().is_some(),
                    self.mode_transition.has_staged_mode()
                );
                self.first_empty_frame_logged = true;
            }
            match self.mode_transition.empty_frame_action() {
                modeset::EmptyFrameAction::Rollback => {
                    return Err(self.rollback_error(
                        "Smithay produced an empty frame before the staged KMS mode reached scanout; no page flip can complete the display transaction".to_owned(),
                    ));
                }
                modeset::EmptyFrameAction::NoModeChange | modeset::EmptyFrameAction::KeepStaged => {
                    return Ok(false);
                }
            }
        }

        // Smithay explicitly requires the primary swapchain render fence to be
        // waited when the frame reports that synchronization is necessary.
        if frame.needs_sync() {
            if let PrimaryPlaneElement::Swapchain(primary) = &frame.primary_element {
                if let Err(error) = primary.sync.wait() {
                    let message =
                        format!("Smithay GLES primary-plane render fence wait failed: {error:?}");
                    return Err(self.rollback_error(message));
                }
            }
        }

        if let Err(error) = self.compositor.queue_frame(()) {
            return Err(
                self.rollback_error(format!("Smithay KMS frame submission failed: {error}"))
            );
        }

        // queue_frame succeeded, but this is not a completed modeset. The
        // matching DRM VBlank records completion in frame_submitted().
        self.mode_transition.frame_queued();
        self.frame_pending = true;
        self.frame_pending_since = Some(Instant::now());
        if !self.first_frame_queued_logged {
            eprintln!(
                "AureaOS graphics: first KMS frame queued; output={}x{} scene_elements={} mapped_toplevels={} wallpaper_element={} named_cursor={} render_fence_sync={}",
                output_size.0,
                output_size.1,
                elements.len(),
                scene.len(),
                wallpaper_element_present,
                scene.native_cursor_asset().is_some(),
                frame.needs_sync()
            );
            self.first_frame_queued_logged = true;
        }
        Ok(true)
    }

    /// Applies the shell-owned Night Light warmth as the final full-output GLES layer.
    ///
    /// The one-pixel premultiplied overlay is uploaded through the same
    /// renderer-local cache as desktop artwork. Keeping only the active
    /// intensity avoids retaining a texture for every slider position.
    fn prepare_display_color_overlay(
        &mut self,
        renderer: &mut GlesRenderer,
        target: &RenderTarget,
        adjustment: DisplayColorAdjustment,
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        const ASSET_ID: &str = "system:night-light-overlay";
        let warmth = adjustment.warmth_percent();
        if warmth == 0 {
            self.desktop_artwork_cache.retain_asset_keys(ASSET_ID, &[]);
            return Ok(());
        }

        // A subtle premultiplied amber layer reduces perceived blue output.
        // Maximum opacity is 28%; the shell's 0–100 policy maps linearly.
        let alpha = (u16::from(warmth) * 72 / 100) as u8;
        let green = (u16::from(alpha) * 3 / 4) as u8;
        let blue = (u16::from(alpha) / 8) as u8;
        let key = DesktopIconTextureKey {
            asset_id: ASSET_ID,
            revision: u64::from(warmth),
            pixel_size: 1,
        };
        let snapshot = ShmBufferSnapshot::from_rgba8(1, 1, vec![alpha, green, blue, alpha])
            .map_err(|error| format!("AureaOS Night Light overlay is invalid: {error}"))?;

        self.desktop_artwork_cache
            .retain_asset_keys(ASSET_ID, &[key]);
        self.desktop_artwork_cache
            .prepare(renderer, key, snapshot)
            .map_err(|error| format!("AureaOS Night Light texture upload failed: {error}"))?;

        if let Some(element) = self.desktop_artwork_cache.render_element(
            &key,
            (0.0, 0.0),
            (
                i32::try_from(target.width())
                    .map_err(|_| "Night Light output width exceeds GLES bounds")?,
                i32::try_from(target.height())
                    .map_err(|_| "Night Light output height exceeds GLES bounds")?,
            ),
            target.effective_scale(),
            smithay::backend::renderer::element::Kind::Unspecified,
        ) {
            // Smithay consumes elements front-to-back. The color layer is
            // deliberately topmost so wallpaper, windows and pointer share
            // the same output color policy.
            elements.insert(0, element.into());
        }
        Ok(())
    }

    /// Completes Smithay's swapchain ownership transition after the matching VBlank.
    pub fn frame_submitted(&mut self) -> Result<bool, String> {
        // DRM devices can deliver VBlank events for CRTCs that have no
        // Smithay frame queued. Never advance the swapchain for those events.
        if !self.frame_pending {
            return Ok(false);
        }

        let completed = self
            .compositor
            .frame_submitted()
            .map(|completed| completed.is_some())
            .map_err(|error| format!("Smithay KMS VBlank completion failed: {error}"))?;
        if completed {
            self.frame_pending = false;
            self.frame_pending_since = None;
            self.mode_transition.frame_completed();
        }
        // A VBlank without a completed Smithay frame is not proof that KMS
        // released the submitted buffer. Keep ownership pending and do not
        // permit another render or a mode rollback.
        Ok(completed)
    }

    /// Returns whether a queued frame is waiting for its matching CRTC VBlank.
    pub fn has_pending_frame(&self) -> bool {
        self.frame_pending
    }

    /// Detects a KMS submission whose matching VBlank has not arrived in time.
    /// This is diagnostic only: it never releases scanout ownership itself.
    pub fn pending_frame_exceeded(&self, timeout: Duration) -> bool {
        self.frame_pending_since
            .is_some_and(|submitted_at| submitted_at.elapsed() >= timeout)
    }

    /// Returns whether the cursor decoder or animation needs another render pass.
    pub fn has_pending_cursor_work(&self) -> bool {
        self.native_cursor_texture
            .as_ref()
            .is_some_and(GlesNativeCursorTexture::has_pending_render_work)
    }

    /// Disables Smithay-managed KMS planes while the libseat session is active.
    ///
    /// This must succeed before the presenter and its GBM buffers are dropped;
    /// otherwise scanout may still reference resources owned by this object.
    pub fn disable(&mut self) -> Result<(), String> {
        self.compositor
            .clear()
            .map_err(|error| format!("Smithay KMS output disable failed: {error}"))?;
        self.frame_pending = false;
        self.frame_pending_since = None;
        Ok(())
    }

    /// Resets swapchain contents after a session/device state transition.
    pub fn reset_buffers(&mut self) {
        self.compositor.reset_buffers();
    }

    /// Returns the CRTC managed by this output.
    pub fn crtc(&self) -> smithay::reexports::drm::control::crtc::Handle {
        self.compositor.crtc()
    }

    /// Borrows the DRM surface retained by Smithay.
    pub fn surface(&self) -> &DrmSurface {
        self.compositor.surface()
    }
}
