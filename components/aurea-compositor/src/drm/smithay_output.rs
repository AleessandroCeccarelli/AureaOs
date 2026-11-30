// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Smithay-owned GLES2/GBM/KMS output composition.
//!
//! This is the replacement boundary for AureaOS-owned framebuffer pools,
//! Vulkan scanout images, CPU readback and custom page-flip bookkeeping.
//! Smithay owns the GBM swapchain, framebuffer export, plane assignment,
//! damage tracking and KMS submission lifecycle.

use std::{collections::HashMap, path::PathBuf};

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
    desktop::{
        DesktopIconTextureKey, desktop_context_menu_asset, desktop_icon_asset,
        desktop_item_geometries, load_desktop_icon_snapshot,
    },
    gles::{
        GlesBackend, desktop_artwork::GlesDesktopArtworkCache,
        native_cursor::GlesNativeCursorTexture, wallpaper::GlesWallpaperTextureCache,
    },
    render::{RenderScene, shm_buffer::ShmBufferSnapshot},
    renderer::RenderTarget,
};

render_elements! {
    AureaGlesRenderElement<=GlesRenderer>;
    Wallpaper=TextureRenderElement<GlesTexture>,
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
    native_cursor_texture: Option<GlesNativeCursorTexture>,
    desktop_artwork_snapshots: HashMap<DesktopIconTextureKey, Option<ShmBufferSnapshot>>,
    native_modes: Vec<(
        crate::drm::output::DrmModeInfo,
        smithay::reexports::drm::control::Mode,
    )>,
    /// True only after queue_frame accepted a frame awaiting its CRTC VBlank.
    frame_pending: bool,
    /// Previous native timing retained until the first frame in the new mode completes.
    staged_previous_mode: Option<smithay::reexports::drm::control::Mode>,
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

        Ok(Self {
            compositor,
            wallpaper_cache: GlesWallpaperTextureCache::default(),
            desktop_artwork_cache: GlesDesktopArtworkCache::default(),
            native_cursor_texture: None,
            desktop_artwork_snapshots: HashMap::new(),
            native_modes,
            frame_pending: false,
            staged_previous_mode: None,
        })
    }

    /// Renders the current Wayland surface trees over the captured desktop color.
    ///
    /// The desktop background and decoded wallpaper come from the immutable
    /// frame snapshot, keeping the visual state and rendered frame consistent.
    /// Wallpaper is submitted as the bottom-most GLES texture element; future
    /// AureaOS-owned scene elements can be added alongside the Wayland elements.
    pub fn render_wayland_surfaces(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        scale: f64,
        output_origin: (i32, i32),
        target: &RenderTarget,
    ) -> Result<bool, String> {
        let (width, height) = self.compositor.current_mode().size();
        let output_size = (u32::from(width), u32::from(height));

        // Smithay DrmCompositor expects render elements front-to-back.
        // Application surfaces therefore precede the wallpaper so the
        // wallpaper remains the bottom-most desktop layer.
        let mut elements = scene
            .render_elements(renderer, scale, output_origin)
            .into_iter()
            .map(Into::into)
            .collect::<Vec<AureaGlesRenderElement>>();

        self.prepare_desktop_artwork(renderer, scene, target, &mut elements)?;
        self.prepare_context_menu_artwork(renderer, scene, target, &mut elements)?;

        // Named Wayland cursor icons are compositor-owned assets. Until the
        // full Xcursor theme decoder is moved out of the legacy Vulkan cache,
        // render the native high-contrast AureaOS arrow through a context-local
        // Smithay texture so the GLES desktop never loses its pointer.
        if scene.native_cursor_asset().is_some() {
            if self.native_cursor_texture.is_none() {
                self.native_cursor_texture = Some(
                    GlesNativeCursorTexture::new(renderer)
                        .map_err(|error| format!("AureaOS native cursor preparation failed: {error}"))?,
                );
            }
            if let Some(cursor) = self
                .native_cursor_texture
                .as_ref()
                .and_then(|texture| texture.render_element(scene, target))
            {
                elements.insert(0, cursor.into());
            }
        }

        if let Some(wallpaper) = scene.desktop().wallpaper() {
            self.wallpaper_cache
                .prepare(renderer, wallpaper)
                .map_err(|error| format!("AureaOS wallpaper preparation failed: {error}"))?;
            if let Some(element) =
                self.wallpaper_cache
                    .render_element(output_size, scale, wallpaper.fit_mode())
            {
                elements.push(element.into());
            }
        } else {
            self.wallpaper_cache.clear();
        }

        let clear_color = scene.desktop().surface().background_color();
        let frame = self
            .compositor
            .render_frame::<_, _>(renderer, &elements, clear_color, FrameFlags::DEFAULT)
            .map_err(|error| format!("Smithay GLES output rendering failed: {error}"))?;

        if frame.is_empty {
            self.abort_staged_mode()?;
            return Ok(false);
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

        self.frame_pending = true;
        Ok(true)
    }

    /// Loads and uploads the visible desktop artwork outside the filesystem hot path.
    fn prepare_desktop_artwork(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        target: &RenderTarget,
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        let theme = scene.context_menu_theme();
        let trash_state = scene.desktop_items().trash_state();
        let geometries = desktop_item_geometries(scene.desktop_items(), target);

        for geometry in geometries {
            let Some(item) = scene
                .desktop_items()
                .items()
                .iter()
                .find(|item| item.id() == &geometry.item_id)
            else {
                continue;
            };
            let Some(descriptor) =
                desktop_icon_asset(item, theme, trash_state, target.effective_scale())
            else {
                continue;
            };
            let key = descriptor.key;

            if !self.desktop_artwork_snapshots.contains_key(&key) {
                let root = std::env::var_os("AUREA_HUMAN_INTERFACES_ROOT")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("/usr/share/aureaos/human-interfaces"));
                let snapshot = match load_desktop_icon_snapshot(&root, &descriptor) {
                    Ok((_, snapshot)) => Some(snapshot),
                    Err(error) => {
                        eprintln!("AureaOS: desktop artwork unavailable: {error}");
                        None
                    }
                };
                self.desktop_artwork_snapshots.insert(key, snapshot);
            }

            let Some(snapshot) = self
                .desktop_artwork_snapshots
                .get(&key)
                .and_then(Option::as_ref)
            else {
                continue;
            };
            self.desktop_artwork_cache
                .prepare(renderer, key, snapshot.clone())
                .map_err(|error| error.to_string())?;

            let location = (
                f64::from(geometry.geometry.x()),
                f64::from(geometry.geometry.y()),
            );
            let size = (
                i32::try_from(geometry.geometry.width())
                    .map_err(|_| "Desktop icon width exceeds GLES bounds")?,
                i32::try_from(geometry.geometry.height())
                    .map_err(|_| "Desktop icon height exceeds GLES bounds")?,
            );

            if let Some(element) = self.desktop_artwork_cache.render_element(
                &key,
                location,
                size,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.push(element.into());
            }

            // Keep the selection treatment in the same renderer-local artwork
            // cache as the icon. It is appended after the icon so the icon is
            // visually above the translucent outline, while both remain below
            // mapped application surfaces and the context menu.
            if geometry.is_selected {
                let selection_key = DesktopIconTextureKey {
                    asset_id: "system:desktop-selection",
                    revision: 1,
                    pixel_size: 64,
                };
                if !self.desktop_artwork_snapshots.contains_key(&selection_key) {
                    self.desktop_artwork_snapshots.insert(
                        selection_key,
                        Some(selection_outline_snapshot()?),
                    );
                }
                if let Some(selection) = self
                    .desktop_artwork_snapshots
                    .get(&selection_key)
                    .and_then(Option::as_ref)
                {
                    self.desktop_artwork_cache
                        .prepare(renderer, selection_key, selection.clone())
                        .map_err(|error| error.to_string())?;
                    if let Some(element) = self.desktop_artwork_cache.render_element(
                        &selection_key,
                        location,
                        size,
                        smithay::backend::renderer::element::Kind::Unspecified,
                    ) {
                        elements.push(element.into());
                    }
                }
            }
        }

        Ok(())
    }

    /// Loads the selected native context-menu artwork and inserts it above
    /// application surfaces but below the pointer, without filesystem work
    /// after the immutable asset snapshot has been captured.
    fn prepare_context_menu_artwork(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        target: &RenderTarget,
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        let Some(menu) = scene.context_menu() else {
            return Ok(());
        };
        let descriptor = desktop_context_menu_asset(scene.context_menu_theme());
        let key = descriptor.key;

        if !self.desktop_artwork_snapshots.contains_key(&key) {
            let root = std::env::var_os("AUREA_HUMAN_INTERFACES_ROOT")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/usr/share/aureaos/human-interfaces"));
            let snapshot = match load_desktop_icon_snapshot(&root, &descriptor) {
                Ok((_, snapshot)) => Some(snapshot),
                Err(error) => {
                    eprintln!("AureaOS: context-menu artwork unavailable: {error}");
                    None
                }
            };
            self.desktop_artwork_snapshots.insert(key, snapshot);
        }

        let Some(snapshot) = self
            .desktop_artwork_snapshots
            .get(&key)
            .and_then(Option::as_ref)
        else {
            return Ok(());
        };

        self.desktop_artwork_cache
            .prepare(renderer, key, snapshot.clone())
            .map_err(|error| error.to_string())?;

        if let Some((location, size)) = context_menu_geometry(menu, target) {
            if let Some(element) = self.desktop_artwork_cache.render_element(
                &key,
                location,
                size,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                // Render elements are front-to-back: put the menu in front of
                // mapped surfaces. The native pointer is inserted at index 0
                // immediately afterwards and remains the topmost scene item.
                elements.insert(0, element.into());
            }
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
            self.staged_previous_mode = None;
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

    /// Disables Smithay-managed KMS planes while the libseat session is active.
    ///
    /// This must succeed before the presenter and its GBM buffers are dropped;
    /// otherwise scanout may still reference resources owned by this object.
    pub fn disable(&mut self) -> Result<(), String> {
        self.compositor
            .clear()
            .map_err(|error| format!("Smithay KMS output disable failed: {error}"))?;
        self.frame_pending = false;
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

    /// Applies the logical output mode to the native KMS timing before rendering.
    /// Ambiguous logical-to-native mappings are rejected rather than guessed.
    pub fn ensure_mode(
        &mut self,
        width: u32,
        height: u32,
        refresh_millihz: u32,
    ) -> Result<(), String> {
        let current = self.compositor.current_mode();

        // Logical output modes intentionally collapse duplicate timings.
        // If the requested logical mode already corresponds to the active
        // native timing, keep it instead of rejecting an otherwise harmless
        // refresh because the monitor also advertises equivalent timings.
        if self.native_modes.iter().any(|(info, native)| {
            *native == current
                && info.width() == width
                && info.height() == height
                && info.refresh_millihz() == refresh_millihz
        }) {
            return Ok(());
        }

        let mut matches = self.native_modes.iter().filter(|(info, _)| {
            info.width() == width
                && info.height() == height
                && info.refresh_millihz() == refresh_millihz
        });
        let native = matches.next().map(|(_, mode)| *mode).ok_or_else(|| {
            format!(
                "no native DRM timing matches requested mode {width}x{height}@{refresh_millihz}mHz"
            )
        })?;
        if matches.next().is_some() {
            return Err(format!(
                "logical mode {width}x{height}@{refresh_millihz}mHz maps to multiple native DRM timings"
            ));
        }
        if current != native {
            if self.frame_pending || self.staged_previous_mode.is_some() {
                return Err(
                    "cannot stage a mode change while a frame or previous mode change is pending"
                        .into(),
                );
            }
            let previous = current;
            self.use_mode(native)?;
            self.compositor.reset_buffers();
            self.staged_previous_mode = Some(previous);
        }
        Ok(())
    }

    /// Aborts a staged mode before KMS accepts a frame in that mode.
    pub fn abort_staged_mode(&mut self) -> Result<(), String> {
        if self.frame_pending {
            return Err("cannot roll back a mode while a KMS frame is pending".into());
        }
        let Some(previous) = self.staged_previous_mode else {
            return Ok(());
        };
        self.compositor.use_mode(previous).map_err(|error| {
            format!(
                "Smithay failed to restore the previous KMS mode after an abandoned change: {error}"
            )
        })?;
        self.compositor.reset_buffers();
        self.staged_previous_mode = None;
        Ok(())
    }

    fn rollback_error(&mut self, original: String) -> String {
        match self.abort_staged_mode() {
            Ok(()) => original,
            Err(rollback) => format!("{original}; mode rollback also failed: {rollback}"),
        }
    }
    /// Stages a native KMS mode and resizes Smithay's GBM swapchain with it.
    pub fn use_mode(&mut self, mode: smithay::reexports::drm::control::Mode) -> Result<(), String> {
        self.compositor
            .use_mode(mode)
            .map_err(|error| format!("Smithay KMS mode change failed: {error}"))
    }
}


/// Creates a small premultiplied-alpha blue outline for selected desktop items.
fn selection_outline_snapshot() -> Result<ShmBufferSnapshot, String> {
    const SIZE: usize = 64;
    const BORDER: usize = 3;
    const ALPHA: u8 = 144;
    // Premultiplied RGBA: every color component is bounded by alpha.
    const COLOR: [u8; 4] = [36, 84, 144, ALPHA];

    let mut pixels = vec![0_u8; SIZE * SIZE * 4];
    for y in 0..SIZE {
        for x in 0..SIZE {
            if x < BORDER || y < BORDER || x >= SIZE - BORDER || y >= SIZE - BORDER {
                let offset = (y * SIZE + x) * 4;
                pixels[offset..offset + 4].copy_from_slice(&COLOR);
            }
        }
    }

    ShmBufferSnapshot::from_rgba8(SIZE as u32, SIZE as u32, pixels)
        .map_err(|error| format!("AureaOS desktop selection artwork is invalid: {error}"))
}

/// Converts the shared global-logical context-menu bounds to one output's
/// transformed physical coordinates. Geometry is output-local and clipped
/// by the KMS target rather than assuming a single-monitor desktop origin.
fn context_menu_geometry(
    menu: &aurea_desktop_api::desktop::DesktopContextMenuLayout,
    target: &RenderTarget,
) -> Option<((f64, f64), (i32, i32))> {
    use smithay::utils::Transform;

    let bounds = menu.placement().bounds();
    let origin = bounds.origin();
    let logical_origin = (origin.x, origin.y);
    let logical_size = (bounds.width(), bounds.height());

    let geometry = if let Some(scale) = target.fractional_scale() {
        crate::render::geometry::surface_geometry_with_fractional_scale(
            logical_origin,
            logical_size,
            1,
            Transform::Normal,
            target.logical_origin(),
            scale,
        )?
    } else {
        crate::render::geometry::surface_geometry(
            logical_origin,
            logical_size,
            1,
            Transform::Normal,
            target.logical_origin(),
            target.scale(),
        )?
    };

    let geometry = crate::render::geometry::transform_geometry_for_output(
        geometry,
        target.width(),
        target.height(),
        target.transform(),
    )?;

    Some((
        (f64::from(geometry.x()), f64::from(geometry.y())),
        (
            i32::try_from(geometry.width()).ok()?,
            i32::try_from(geometry.height()).ok()?,
        ),
    ))
}


#[cfg(test)]
mod context_menu_geometry_tests {
    use super::context_menu_geometry;
    use aurea_desktop_api::desktop::{DesktopContextMenuLayout, DesktopPoint, DesktopRect};
    use crate::{
        output::{DisplayOutput, OutputMode},
        renderer::RenderTarget,
    };

    fn target(origin: (i32, i32), scale: u32) -> RenderTarget {
        let mode = OutputMode::new(1920, 1080, 60_000).unwrap();
        let output = DisplayOutput::new(1, "DP-1", vec![mode], mode, scale).unwrap();
        RenderTarget::from_output(&output, origin).unwrap()
    }

    fn menu(anchor: DesktopPoint, output: DesktopRect) -> DesktopContextMenuLayout {
        DesktopContextMenuLayout::at(anchor, output).unwrap()
    }

    #[test]
    fn context_menu_uses_output_local_coordinates_at_native_scale() {
        let output = DesktopRect::new(DesktopPoint::new(0, 0), 1920, 1080).unwrap();
        let menu = menu(DesktopPoint::new(300, 200), output);

        assert_eq!(
            context_menu_geometry(&menu, &target((0, 0), 1)),
            Some(((300.0, 200.0), (248, 160)))
        );
    }

    #[test]
    fn context_menu_scales_its_bounds_for_hidpi_outputs() {
        let output = DesktopRect::new(DesktopPoint::new(0, 0), 1920, 1080).unwrap();
        let menu = menu(DesktopPoint::new(300, 200), output);

        assert_eq!(
            context_menu_geometry(&menu, &target((0, 0), 2)),
            Some(((600.0, 400.0), (496, 320)))
        );
    }

    #[test]
    fn context_menu_coordinates_are_relative_to_the_monitor_under_pointer() {
        let output = DesktopRect::new(DesktopPoint::new(1920, 0), 1920, 1080).unwrap();
        let menu = menu(DesktopPoint::new(2100, 200), output);

        assert_eq!(
            context_menu_geometry(&menu, &target((1920, 0), 1)),
            Some(((180.0, 200.0), (248, 160)))
        );
    }
}

#[cfg(test)]
mod selection_outline_tests {
    use super::selection_outline_snapshot;

    #[test]
    fn selection_outline_has_transparent_center_and_premultiplied_border() {
        let snapshot = selection_outline_snapshot().unwrap();
        assert_eq!((snapshot.width(), snapshot.height()), (64, 64));

        let border = &snapshot.pixels()[0..4];
        assert_eq!(border, [36, 84, 144, 144]);

        let center_offset = (32 * 64 + 32) * 4;
        assert_eq!(
            &snapshot.pixels()[center_offset..center_offset + 4],
            [0, 0, 0, 0]
        );

        assert!(snapshot
            .pixels()
            .chunks_exact(4)
            .all(|pixel| pixel[0] <= pixel[3]
                && pixel[1] <= pixel[3]
                && pixel[2] <= pixel[3]));
    }
}
