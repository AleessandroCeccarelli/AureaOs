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
    // A queued page flip normally completes on the next CRTC VBlank. If the
    // notifier never delivers that event, stop the affected KMS output rather
    // than waiting forever or releasing a buffer that may still be scanned out.
    const KMS_FRAME_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3);
    let expired_frames = state
        .smithay_outputs
        .expired_pending_frames(KMS_FRAME_TIMEOUT);
    if !expired_frames.is_empty() {
        let mut disable_errors = Vec::new();
        for output_id in &expired_frames {
            if let Err(error) = state.smithay_outputs.disable_output(*output_id) {
                disable_errors.push(error);
            }
        }

        let rollback = if disable_errors.is_empty() {
            state.smithay_outputs.abort_staged_mode_batch()
        } else {
            Err(disable_errors.join("; "))
        };
        let mut message = format!(
            "AureaOS: no matching DRM VBlank arrived within {} seconds for output(s) {}; KMS output disable was attempted",
            KMS_FRAME_TIMEOUT.as_secs(),
            expired_frames
                .iter()
                .map(u128::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        );

        match rollback {
            Ok(()) => {
                // A successfully disabled output no longer scans out its
                // presenter buffers. It can now be detached from the logical
                // Wayland inventory without taking down unrelated displays.
                for output_id in &expired_frames {
                    state.smithay_outputs.remove(*output_id);
                    state.drm_display_identities.remove(*output_id);
                    state.compositor.unpublish_wayland_output(*output_id);
                    state.compositor.forget_output_frame_state(*output_id);
                    state.compositor.output_manager().unregister(*output_id);
                }
                if let Err(error) = state
                    .display_inventory
                    .reconcile_manager(state.compositor.output_manager())
                {
                    message.push_str(&format!(
                        "; disabled output inventory reconciliation failed: {error}"
                    ));
                    if let Some(transaction) = state.pending_display_configuration.take() {
                        transaction.complete(Err(message.clone()));
                    }
                    return Err(io::Error::other(message));
                }
                state.compositor.center_pointer_on_primary_output();
                state.compositor.request_all_output_frames();
                tracing::warn!(
                    outputs = ?expired_frames,
                    "AureaOS: isolated KMS output(s) after VBlank timeout; remaining outputs stay active"
                );
            }
            Err(error) => {
                message.push_str(&format!("; KMS mode rollback could not complete: {error}"));
                if let Some(transaction) = state.pending_display_configuration.take() {
                    transaction.complete(Err(message.clone()));
                }
                return Err(io::Error::other(message));
            }
        }

        if let Some(transaction) = state.pending_display_configuration.take() {
            transaction.complete(Err(message));
        }
    }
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
        let color_adjustment = state.display_color.adjustment();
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
        let render_result = {
            let mut backend =
                SmithayGlesOutputBackend::new(presenter, renderer.renderer(), color_adjustment);
            match candidate_target {
                Some(target) => {
                    compositor.render_output_with_target(&mut backend, output_id, target)
                }
                None => compositor.render_output(&mut backend, output_id),
            }
        };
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
