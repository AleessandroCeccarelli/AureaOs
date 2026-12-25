// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Isolation and retirement of outputs whose page-flip deadline expired.

use std::{io, time::Duration};

use crate::server::state::WaylandState;

/// Disable and detach outputs that did not complete their pending page flip.
pub(super) fn retire_expired_outputs(state: &mut WaylandState) -> io::Result<()> {
    // A queued page flip normally completes on the next CRTC VBlank. If the
    // notifier never delivers that event, stop the affected KMS output rather
    // than waiting forever or releasing a buffer that may still be scanned out.
    const KMS_FRAME_TIMEOUT: Duration = Duration::from_secs(3);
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

    Ok(())
}
