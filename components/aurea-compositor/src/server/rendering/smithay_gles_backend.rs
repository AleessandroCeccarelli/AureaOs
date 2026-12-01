// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Adapts one Smithay GLES presenter to the compositor render-backend contract.

use std::io;

use crate::{drm::smithay_output::SmithayDrmOutput, renderer::RenderTarget};

/// Adapts one Smithay GLES presenter to AureaOS's backend-independent renderer contract.
pub(super) struct SmithayGlesOutputBackend<'a> {
    presenter: &'a mut SmithayDrmOutput,
    renderer: &'a mut smithay::backend::renderer::gles::GlesRenderer,
    frame_dmabufs: Vec<smithay::reexports::wayland_server::protocol::wl_buffer::WlBuffer>,
}

impl<'a> SmithayGlesOutputBackend<'a> {
    pub(super) fn new(
        presenter: &'a mut SmithayDrmOutput,
        renderer: &'a mut smithay::backend::renderer::gles::GlesRenderer,
    ) -> Self {
        Self {
            presenter,
            renderer,
            frame_dmabufs: Vec::new(),
        }
    }

    pub(super) fn take_frame_dmabufs(
        &mut self,
    ) -> Vec<smithay::reexports::wayland_server::protocol::wl_buffer::WlBuffer> {
        std::mem::take(&mut self.frame_dmabufs)
    }
}

impl crate::renderer::RenderBackend for SmithayGlesOutputBackend<'_> {
    type Error = io::Error;

    fn render_frame(
        &mut self,
        target: &RenderTarget,
        scene: &crate::render::RenderScene<'_>,
    ) -> Result<(), Self::Error> {
        self.frame_dmabufs = scene
            .dmabuf_snapshots()
            .into_iter()
            .map(|snapshot| snapshot.buffer)
            .collect();

        self.presenter
            .ensure_mode(target.width(), target.height(), target.refresh_millihz())
            .map_err(io::Error::other)?;
        self.presenter
            .render_wayland_surfaces(
                self.renderer,
                scene,
                target.effective_scale(),
                target.logical_origin(),
                target,
            )
            .map(|_| ())
            .map_err(io::Error::other)
    }
}
