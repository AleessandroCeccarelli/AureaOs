// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dispatches requested output frames to Smithay's GLES/GBM/KMS presenters.

use std::io;

use crate::{
    drm::smithay_output::SmithayDrmOutput, renderer::RenderTarget, server::state::WaylandState,
};

/// Adapts one Smithay GLES presenter to AureaOS's backend-independent renderer contract.
struct SmithayGlesOutputBackend<'a> {
    presenter: &'a mut SmithayDrmOutput,
    renderer: &'a mut smithay::backend::renderer::gles::GlesRenderer,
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
        match self.presenter.render_wayland_surfaces(
            self.renderer,
            scene,
            target.effective_scale(),
            target.logical_origin(),
            target,
        ) {
            Ok(_) => Ok(()),
            Err(error) => {
                // A rendering/fence/submission failure before queue_frame
                // acceptance must not leave the logical output on a staged mode.
                let rollback = self.presenter.abort_staged_mode();
                match rollback {
                    Ok(()) => Err(io::Error::other(error)),
                    Err(rollback_error) => Err(io::Error::other(format!(
                        "{error}; previous output mode could not be restored: {rollback_error}"
                    ))),
                }
            }
        }
    }
}

pub(super) fn render_pending_outputs(state: &mut WaylandState) -> io::Result<()> {
    // Smithay presenters are rendered through the same immutable scene and
    // output-target contract as every AureaOS backend. Their swapchain and KMS
    // submission remain entirely owned by Smithay.
    let smithay_pending = state
        .smithay_outputs
        .iter()
        .filter_map(|(output_id, _)| {
            state
                .compositor
                .has_pending_output_frame(*output_id)
                .then_some(*output_id)
        })
        .collect::<Vec<_>>();

    for output_id in smithay_pending {
        let node = smithay::backend::drm::DrmNode::from_dev_id((output_id >> 32) as u64)
            .map_err(io::Error::other)?;
        let (compositor, presenters, renderers) = (
            &mut state.compositor,
            &mut state.smithay_outputs,
            &mut state.gles_backends,
        );
        let presenter = presenters.get_mut(output_id).ok_or_else(|| {
            io::Error::other(format!(
                "Smithay presenter disappeared for output {output_id}"
            ))
        })?;
        // A new mode or frame must never replace buffers still owned by KMS.
        // Wait for the matching CRTC VBlank before advancing this output.
        if presenter.has_pending_frame() {
            continue;
        }
        let renderer = renderers.get_mut(&node).ok_or_else(|| {
            io::Error::other(format!(
                "GLES2/EGL renderer disappeared for output {output_id}"
            ))
        })?;
        let mut backend = SmithayGlesOutputBackend {
            presenter,
            renderer: renderer.renderer(),
        };
        compositor
            .render_output(&mut backend, output_id)
            .map_err(|error| {
                io::Error::other(format!(
                    "AureaOS: Smithay GLES rendering failed for output {output_id}: {error}"
                ))
            })?;
    }

    Ok(())
}
