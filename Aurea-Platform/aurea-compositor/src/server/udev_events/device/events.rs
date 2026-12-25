// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM kernel event dispatch and presentation safe points.

use std::io;

use smithay::backend::drm::DrmNode;
use aurea_kms::KmsKernelEvent;

use super::super::super::state::WaylandState;
use super::reconcile::{retry_invalidated_kms_batch, retry_queued_device_changes};

pub(super) fn handle_native_vblank(
    state: &mut WaylandState,
    node: DrmNode,
    crtc: drm::control::crtc::Handle,
    completes_frame: bool,
) {
    if completes_frame {
        // The transitional presenter advances only on a matching page flip.
        // A standalone VBlank is a retry safe point, not presentation completion.
        match state.smithay_outputs.on_vblank(node, crtc) {
            Ok(Some(output_id)) => {
                // The matching CRTC page flip confirms that a queued frame
                // reached scanout. Complete client callbacks only now, not
                // when rendering or KMS queue submission merely succeeds.
                state.compositor.complete_frame_callbacks(output_id);
                if let Some(transaction) = state.pending_display_configuration.as_mut() {
                    transaction.on_vblank(output_id);
                }
                retry_invalidated_kms_batch(state);
                super::super::super::display_configuration::complete_if_ready(state);
                // Completing the last participant VBlank can release a
                // deferred Udev refresh even when no invalidated KMS batch
                // needed recovery. The retry helper itself verifies that
                // the display transaction and staged batch are fully clear.
                retry_queued_device_changes(state);
                return;
            }
            Ok(None) if state.smithay_outputs.owns_crtc(node, crtc) => {
                retry_invalidated_kms_batch(state);
                retry_queued_device_changes(state);
                return;
            }
            Ok(None) => {}
            Err(error) => {
                // A failed VBlank completion leaves the submitted
                // swapchain buffer owned until KMS has been explicitly
                // quiesced. Clear this output first; only then can its
                // pending-frame guard be released and the batch rolled back.
                let output_disable = state
                    .smithay_outputs
                    .output_for_crtc(node, crtc)
                    .ok_or_else(|| format!("no Smithay presenter owns {node}, CRTC {crtc:?}"))
                    .and_then(|output_id| state.smithay_outputs.disable_output(output_id));
                let rollback = state.smithay_outputs.abort_staged_mode_batch();
                let message = match (output_disable, rollback) {
                    (Ok(()), Ok(())) => format!(
                        "GLES presentation completion failed for {node}, CRTC {crtc:?}: {error}; output was safely disabled"
                    ),
                    (Err(disable_error), Ok(())) => format!(
                        "Smithay GLES presentation completion failed for {node}, CRTC {crtc:?}: {error}; output disable failed: {disable_error}"
                    ),
                    (Ok(()), Err(rollback_error)) => format!(
                        "Smithay GLES presentation completion failed for {node}, CRTC {crtc:?}: {error}; KMS transaction rollback failed: {rollback_error}"
                    ),
                    (Err(disable_error), Err(rollback_error)) => format!(
                        "Smithay GLES presentation completion failed for {node}, CRTC {crtc:?}: {error}; output disable failed: {disable_error}; KMS transaction rollback failed: {rollback_error}"
                    ),
                };
                if let Some(transaction) = state.pending_display_configuration.take() {
                    transaction.complete(Err(message.clone()));
                }
                state.error = Some(io::Error::other(message));
                return;
            }
        }
    }

    // An event unrelated to a queued frame is still a safe event-loop point:
    // a previous rollback attempt must not depend on another frame request.
    retry_invalidated_kms_batch(state);
    retry_queued_device_changes(state);
}

pub(super) fn handle_native_kms_event(state: &mut WaylandState, node: DrmNode, event: KmsKernelEvent) {
    match event {
        KmsKernelEvent::PageFlip { crtc_id, .. } => {
            handle_native_vblank(state, node, drm::control::crtc::Handle::from(crtc_id), true);
        }
        KmsKernelEvent::Vblank { crtc_id, .. } => {
            handle_native_vblank(state, node, drm::control::crtc::Handle::from(crtc_id), false);
        }
        KmsKernelEvent::Unknown { payload } => {
            tracing::debug!(%node, payload_len = payload.len(), "AureaOS ignored an unrecognized DRM event");
        }
    }
}

pub(super) fn handle_native_kms_error(state: &mut WaylandState, node: DrmNode, error: String) {
    let disable = state.smithay_outputs.disable_device(node.dev_id());
    let rollback = state.smithay_outputs.abort_staged_mode_batch();
    let message = match (disable, rollback) {
        (Ok(()), Ok(())) => format!("DRM device {node}: {error}; affected outputs were safely disabled"),
        (Err(disable_error), Ok(())) => format!("DRM device {node}: {error}; output disable failed: {disable_error}"),
        (Ok(()), Err(rollback_error)) => format!("DRM device {node}: {error}; KMS transaction rollback failed: {rollback_error}"),
        (Err(disable_error), Err(rollback_error)) => format!("DRM device {node}: {error}; output disable failed: {disable_error}; KMS transaction rollback failed: {rollback_error}"),
    };
    if let Some(transaction) = state.pending_display_configuration.take() {
        transaction.complete(Err(message.clone()));
    }
    state.error = Some(io::Error::other(message));
}
