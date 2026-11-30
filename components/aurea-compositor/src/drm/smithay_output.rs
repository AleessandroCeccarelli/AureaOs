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

use smithay::{
    backend::{
        allocator::{
            Fourcc,
            gbm::{GbmAllocator, GbmBufferFlags, GbmDevice},
        },
        drm::{
            DrmDeviceFd, DrmNode, DrmSurface,
            compositor::{DrmCompositor, FrameFlags, PrimaryPlaneElement},
            exporter::gbm::GbmFramebufferExporter,
        },
        renderer::gles::GlesRenderer,
    },
    output::Output,
    utils::{Buffer, Size},
};

use crate::{gles::GlesBackend, render::RenderScene};

/// Smithay's native per-output DRM compositor type used by AureaOS.
pub type NativeDrmCompositor = DrmCompositor<
    GbmAllocator<DrmDeviceFd>,
    GbmFramebufferExporter<DrmDeviceFd>,
    (),
    DrmDeviceFd,
>;

/// A single physical output driven by Smithay's GLES/GBM/KMS pipeline.
pub struct SmithayDrmOutput {
    compositor: NativeDrmCompositor,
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
        gbm: GbmDevice<DrmDeviceFd>,
        cursor_size: Size<u32, Buffer>,
        gles: &GlesBackend,
    ) -> Result<Self, String> {
        let allocator = GbmAllocator::new(
            gbm.clone(),
            GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT,
        );
        let exporter = GbmFramebufferExporter::new(gbm.clone(), Some(node));
        let renderer_formats = gles
            .display()
            .dmabuf_render_formats()
            .iter()
            .copied();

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

        Ok(Self { compositor })
    }

    /// Renders mapped Wayland surface trees and queues the resulting KMS frame.
    ///
    /// AureaOS-owned desktop artwork and wallpaper are deliberately not faked
    /// as client surfaces here; they must be supplied as native Smithay render
    /// elements by the scene adapter before this becomes the active dispatcher.
    pub fn render_wayland_surfaces(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        scale: f64,
        output_origin: (i32, i32),
        clear_color: [f32; 4],
    ) -> Result<bool, String> {
        let elements = scene.render_elements(renderer, scale, output_origin);
        let frame = self
            .compositor
            .render_frame::<_, _>(renderer, &elements, clear_color, FrameFlags::DEFAULT)
            .map_err(|error| format!("Smithay GLES output rendering failed: {error}"))?;

        if frame.is_empty {
            return Ok(false);
        }

        // Smithay explicitly requires the primary swapchain render fence to be
        // waited when the frame reports that synchronization is necessary.
        if frame.needs_sync() {
            if let PrimaryPlaneElement::Swapchain(primary) = &frame.primary_element {
                primary.sync.wait();
            }
        }

        self.compositor
            .queue_frame(())
            .map_err(|error| format!("Smithay KMS frame submission failed: {error}"))?;

        Ok(true)
    }

    /// Completes Smithay's swapchain ownership transition after the matching VBlank.
    pub fn frame_submitted(&mut self) -> Result<bool, String> {
        self.compositor
            .frame_submitted()
            .map(|completed| completed.is_some())
            .map_err(|error| format!("Smithay KMS VBlank completion failed: {error}"))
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

    /// Stages a native KMS mode and resizes Smithay's GBM swapchain with it.
    pub fn use_mode(
        &mut self,
        mode: smithay::reexports::drm::control::Mode,
    ) -> Result<(), String> {
        self.compositor
            .use_mode(mode)
            .map_err(|error| format!("Smithay KMS mode change failed: {error}"))
    }
}
