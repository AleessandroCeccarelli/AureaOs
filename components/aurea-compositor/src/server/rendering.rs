// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dispatches requested output frames to Smithay's GLES/GBM/KMS presenters.

mod smithay_gles_backend;

use std::io;

use crate::server::state::WaylandState;

use smithay_gles_backend::SmithayGlesOutputBackend;

pub(super) fn render_pending_outputs(state: &mut WaylandState) -> io::Result<()> {
    // An unplugged participant invalidates the whole mode transaction. Retry
    // its rollback at this event-loop safe point, but never render through an
    // unresolved transaction or while a participant still owns a queued frame.
    match state.smithay_outputs.retry_invalidated_mode_batch() {
        Ok(true) => {
            super::display_configuration::discard_invalidated_if_rolled_back(state);
        }
        Ok(false) => return Ok(()),
        Err(error) => {
            return Err(io::Error::other(format!(
                "AureaOS: retrying invalidated KMS mode transaction failed: {error}"
            )));
        }
    }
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
        let node = match smithay::backend::drm::DrmNode::from_dev_id((output_id >> 32) as u64) {
            Ok(node) => node,
            Err(error) => {
                return Err(render_failure(state, output_id, error.to_string()));
            }
        };
        if state.smithay_outputs.get(output_id).is_none() {
            return Err(render_failure(
                state,
                output_id,
                format!("Smithay presenter disappeared for output {output_id}"),
            ));
        }
        // A new mode or frame must never replace buffers still owned by KMS.
        // Wait for the matching CRTC VBlank before advancing this output.
        if state
            .smithay_outputs
            .get(output_id)
            .is_some_and(|presenter| presenter.has_pending_frame())
        {
            continue;
        }
        if !state.gles_backends.contains_key(&node) {
            return Err(render_failure(
                state,
                output_id,
                format!("GLES2/EGL renderer disappeared for output {output_id}"),
            ));
        }
        // During a physical display transaction the first frame must use
        // the detached candidate dimensions/scale/layout, not the still-live
        // Wayland configuration. Ordinary frames keep using the live target.
        let candidate_target = state
            .pending_display_configuration
            .as_ref()
            .and_then(|transaction| transaction.render_target(output_id));
        // Snapshot client DMA-BUF resources before rendering. The clones
        // outlive this scene and are attached to the output's submitted frame
        // until its VBlank replaces the previous scanout set.
        let frame_buffers = state
            .compositor
            .render_scene()
            .dmabuf_snapshots()
            .into_iter()
            .map(|snapshot| snapshot.buffer)
            .collect::<Vec<_>>();

        let (compositor, presenters, renderers) = (
            &mut state.compositor,
            &mut state.smithay_outputs,
            &mut state.gles_backends,
        );
        let presenter = presenters
            .get_mut(output_id)
            .expect("presenter existence was checked before borrowing render state");
        let renderer = renderers
            .get_mut(&node)
            .expect("renderer existence was checked before borrowing render state");
        let mut backend = SmithayGlesOutputBackend::new(presenter, renderer.renderer());
        let render_result = match candidate_target {
            Some(target) => compositor.render_output_with_target(&mut backend, output_id, target),
            None => compositor.render_output(&mut backend, output_id),
        };
        drop(backend);
        if let Err(error) = render_result {
            let rollback = presenters.abort_staged_mode_batch();
            let message = match rollback {
                Ok(()) => format!(
                    "AureaOS: Smithay GLES rendering failed for output {output_id}: {error}"
                ),
                Err(rollback_error) => format!(
                    "AureaOS: Smithay GLES rendering failed for output {output_id}: {error}; KMS transaction rollback failed: {rollback_error}"
                ),
            };
            return Err(fail_pending_display_transaction(state, message));
        }

        if state
            .smithay_outputs
            .get(output_id)
            .is_some_and(|presenter| presenter.has_pending_frame())
        {
            state
                .compositor
                .begin_dmabuf_frame(output_id, frame_buffers);
        }
    }

    Ok(())
}

/// Rolls back staged KMS modes for every failure before frame submission.
fn render_failure(state: &mut WaylandState, output_id: u128, error: String) -> io::Error {
    let rollback = state.smithay_outputs.abort_staged_mode_batch();
    let message = match rollback {
        Ok(()) => format!(
            "AureaOS: Smithay GLES rendering preparation failed for output {output_id}: {error}"
        ),
        Err(rollback_error) => format!(
            "AureaOS: Smithay GLES rendering preparation failed for output {output_id}: {error}; KMS transaction rollback failed: {rollback_error}"
        ),
    };
    fail_pending_display_transaction(state, message)
}

/// Resolves the public request when a pre-presentation rendering failure aborts
/// its KMS batch. The event loop will then report the same fatal graphics error.
fn fail_pending_display_transaction(state: &mut WaylandState, message: String) -> io::Error {
    if let Some(transaction) = state.pending_display_configuration.take() {
        transaction.complete(Err(message.clone()));
    }
    io::Error::other(message)
}
