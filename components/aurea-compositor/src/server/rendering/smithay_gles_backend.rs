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
}

impl<'a> SmithayGlesOutputBackend<'a> {
    pub(super) fn new(
        presenter: &'a mut SmithayDrmOutput,
        renderer: &'a mut smithay::backend::renderer::gles::GlesRenderer,
    ) -> Self {
        Self {
            presenter,
            renderer,
        }
    }
}

impl crate::renderer::RenderBackend for SmithayGlesOutputBackend<'_> {
    type Error = io::Error;

    fn render_frame(
        &mut self,
        target: &RenderTarget,
        scene: &crate::render::RenderScene<'_>,
    ) -> Result<(), Self::Error> {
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

    fn frame_queued(&self) -> bool {
        self.presenter.has_pending_frame()
    }
}
