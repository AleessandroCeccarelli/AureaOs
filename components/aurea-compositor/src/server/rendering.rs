// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dispatches requested output frames to Smithay's GLES/GBM/KMS presenters.

mod smithay_gles_backend;

use std::io;

use crate::{renderer::RenderTarget, server::state::WaylandState};

use smithay_gles_backend::SmithayGlesOutputBackend;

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
        let render_result = compositor.render_output(&mut backend, output_id);
        drop(backend);
        if let Err(error) = render_result {
            let rollback = presenters.abort_staged_mode_batch();
            return Err(io::Error::other(match rollback {
                Ok(()) => format!(
                    "AureaOS: Smithay GLES rendering failed for output {output_id}: {error}"
                ),
                Err(rollback_error) => format!(
                    "AureaOS: Smithay GLES rendering failed for output {output_id}: {error}; KMS transaction rollback failed: {rollback_error}"
                ),
            }));
        }
    }

    Ok(())
}
