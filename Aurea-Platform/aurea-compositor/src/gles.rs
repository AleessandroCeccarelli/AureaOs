// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Smithay GLES2/EGL renderer ownership.
//!
//! This module deliberately contains no AureaOS shader, buffer allocator,
//! presentation queue or GPU-discovery implementation. EGL and GLES objects
//! are created by Smithay from the GBM device opened for the owning DRM node.

use std::{error::Error, fmt, os::fd::OwnedFd};

#[path = "gles/backdrop.rs"]
pub mod backdrop;
#[path = "gles/capture_budget.rs"]
pub mod capture_budget;
#[path = "gles/capture_output.rs"]
pub mod capture_output;
#[path = "gles/capture_readback.rs"]
pub mod capture_readback;
#[path = "gles/capture_render.rs"]
pub mod capture_render;
#[path = "gles/capture_target.rs"]
pub mod capture_target;
#[path = "gles/capture_target_pool.rs"]
pub mod capture_target_pool;
#[path = "gles/desktop_artwork.rs"]
pub mod desktop_artwork;
#[path = "gles/drag_preview.rs"]
pub mod drag_preview;
#[path = "gles/native_cursor.rs"]
pub mod native_cursor;
#[path = "gles/tab_strip.rs"]
pub mod tab_strip;
#[path = "gles/wallpaper.rs"]
pub mod wallpaper;
#[path = "gles/window_chrome.rs"]
pub mod window_chrome;
#[path = "gles/window_focus.rs"]
pub mod window_focus;
#[path = "gles/window_shadow.rs"]
pub mod window_shadow;

use gbm::Device as GbmDevice;
use smithay::backend::{
    allocator::format::FormatSet,
    egl::{context::EGLContext, display::EGLDisplay},
    renderer::{ImportDma, gles::GlesRenderer},
};

/// Failure while initializing the Smithay GLES2 renderer for a DRM device.
#[derive(Debug)]
pub struct GlesBackendInitError {
    stage: &'static str,
    message: String,
}

impl GlesBackendInitError {
    fn new(stage: &'static str, error: impl fmt::Display) -> Self {
        Self {
            stage,
            message: error.to_string(),
        }
    }
}

impl fmt::Display for GlesBackendInitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "GLES/EGL {} initialization failed: {}",
            self.stage, self.message
        )
    }
}

impl Error for GlesBackendInitError {}

/// One Smithay-managed EGL display and GLES2 renderer for a DRM device.
///
/// The EGL display owns the GBM native display object. The GLES renderer owns
/// its EGL context. Keeping both here makes their lifetime explicit and
/// prevents the GBM/EGL resources from being torn down before the renderer.
pub struct GlesBackend {
    gbm: GbmDevice<OwnedFd>,
    display: EGLDisplay,
    renderer: GlesRenderer,
}

impl GlesBackend {
    /// Initializes EGL and Smithay's GLES2 renderer on the device-owned GBM instance.
    ///
    /// The GBM device is supplied by the DRM lifecycle manager and shared with
    /// KMS swapchain allocation. This prevents parallel GBM instances from
    /// being created for the same DRM node.
    pub fn new(gbm: GbmDevice<DrmDeviceFd>) -> Result<Self, GlesBackendInitError> {
        // Smithay requires this call to be unsafe because external EGL users
        // could terminate a display created with the same native parameters.
        // AureaOS centralizes EGL ownership in this backend and does not call
        // eglTerminate through another library.
        let display = unsafe { EGLDisplay::new(gbm.clone()) }
            .map_err(|error| GlesBackendInitError::new("display", error))?;

        let context = EGLContext::new(&display)
            .map_err(|error| GlesBackendInitError::new("context", error))?;

        // Smithay requires that this context is not current on another thread.
        // The compositor initializes and uses its renderer on the Calloop
        // thread, so the context has a single-threaded owner.
        let renderer = unsafe { GlesRenderer::new(context) }
            .map_err(|error| GlesBackendInitError::new("renderer", error))?;

        Ok(Self {
            gbm,
            display,
            renderer,
        })
    }

    /// GBM device used to allocate renderable and scanout buffers.
    ///
    /// The caller must use the same device for the DRM output's allocator
    /// and framebuffer exporter so buffer ownership stays on one DRM node.
    pub fn gbm_device(&self) -> &GbmDevice<DrmDeviceFd> {
        &self.gbm
    }

    /// DMA-BUF formats and modifiers EGL can import as GLES textures.
    pub fn dmabuf_formats(&self) -> FormatSet {
        self.renderer.dmabuf_formats()
    }

    /// Mutable access to the Smithay GLES2 renderer.
    pub fn renderer(&mut self) -> &mut GlesRenderer {
        &mut self.renderer
    }

    /// Access to the EGL display used by this renderer.
    pub fn display(&self) -> &EGLDisplay {
        &self.display
    }
}
