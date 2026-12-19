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
mod backdrop;
mod capture;
mod lifecycle;
mod modeset;
mod scene;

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
        GlesBackend,
        backdrop::{BackdropMaterial, GlesBackdropManager},
        desktop_artwork::GlesDesktopArtworkCache,
        drag_preview::GlesDragPreviewCache,
        native_cursor::GlesNativeCursorTexture,
        tab_strip::GlesTabStripCache,
        wallpaper::GlesWallpaperTextureCache,
        window_chrome::GlesWindowChromeCache,
        window_focus::GlesWindowFocusManager,
        window_shadow::GlesWindowShadowCache,
    },
    render::{RenderScene, shm_buffer::ShmBufferSnapshot},
    renderer::RenderTarget,
};

render_elements! {
    AureaGlesRenderElement<=GlesRenderer>;
    Texture=TextureRenderElement<GlesTexture>,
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
    window_focus_manager: GlesWindowFocusManager,
    window_shadow_cache: GlesWindowShadowCache,
    backdrop_manager: GlesBackdropManager,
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
            window_focus_manager: GlesWindowFocusManager::default(),
            window_shadow_cache: GlesWindowShadowCache::default(),
            backdrop_manager: GlesBackdropManager::default(),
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
        // Resolve the material from the same Light/Dark and accessibility
        // snapshot used by the rest of the shell. Never carry a Light tint into
        // Dark mode, and make reduced transparency an actually opaque surface.
        let backdrop_material = match (scene.context_menu_theme(), scene.reduced_transparency()) {
            (crate::desktop::DesktopTheme::Light, true) => BackdropMaterial::opaque_light(),
            (crate::desktop::DesktopTheme::Dark, true) => BackdropMaterial::opaque_dark(),
            (crate::desktop::DesktopTheme::Light, false) => BackdropMaterial::acrylic(),
            (crate::desktop::DesktopTheme::Dark, false) => BackdropMaterial::acrylic_dark(),
        };
        self.backdrop_manager.set_material(backdrop_material);
        // Compile output-local Acrylic programs once, on the live GLES owner
        // thread. A material shader failure must not prevent ordinary desktop
        // composition; translucent surfaces remain on their non-blurred path.
        if let Err(error) = self.initialize_backdrop_materials(renderer) {
            eprintln!(
                "AureaOS graphics: backdrop material shaders unavailable; continuing without Acrylic blur: {error}"
            );
        }

        let (width, height) = self.compositor.current_mode().size();
        let output_size = (u32::from(width), u32::from(height));

        let (elements, wallpaper_element_present) = self.prepare_scene_elements(
            renderer,
            scene,
            scale,
            output_origin,
            target,
            output_size,
            color_adjustment,
        )?;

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
        if frame.needs_sync()
            && let PrimaryPlaneElement::Swapchain(primary) = &frame.primary_element
            && let Err(error) = primary.sync.wait()
        {
            let message = format!("Smithay GLES primary-plane render fence wait failed: {error:?}");
            return Err(self.rollback_error(message));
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

    /// Returns the CRTC managed by this output.
    pub fn crtc(&self) -> smithay::reexports::drm::control::crtc::Handle {
        self.compositor.crtc()
    }
}
