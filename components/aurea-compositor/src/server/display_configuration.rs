// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Asynchronous display-configuration transaction primitives.

mod transaction;

use std::io;

use super::state::WaylandState;

pub(super) use transaction::PendingDisplayConfiguration;

/// Commits a prepared logical candidate only after both transaction trackers
/// confirm that every first post-modeset frame completed successfully.
pub(super) fn complete_if_ready(state: &mut WaylandState) {
    let transaction_ready = state
        .pending_display_configuration
        .as_ref()
        .is_some_and(PendingDisplayConfiguration::is_ready);
    if !transaction_ready || !state.smithay_outputs.staged_mode_batch_ready() {
        return;
    }

    let Some(transaction) = state.pending_display_configuration.take() else {
        return;
    };
    let (candidate, changed_outputs) = match transaction.into_candidate() {
        Ok(candidate) => candidate,
        Err(transaction) => {
            state.pending_display_configuration = Some(transaction);
            return;
        }
    };

    let display = state.display.handle();
    if let Err(error) = state.compositor.commit_prepared_output_configurations(
        &display,
        &changed_outputs,
        candidate,
    ) {
        let rollback = state.smithay_outputs.abort_staged_mode_batch();
        state.error = Some(io::Error::other(match rollback {
            Ok(()) => format!(
                "AureaOS: Wayland publication failed for display transaction: {error}"
            ),
            Err(rollback_error) => format!(
                "AureaOS: Wayland publication failed for display transaction: {error}; KMS rollback failed: {rollback_error}"
            ),
        }));
        return;
    }

    if let Err(error) = state.smithay_outputs.finalize_staged_mode_batch() {
        // Publication has succeeded, so this is a critical ownership failure:
        // retain the new logical state and report that KMS rollback metadata
        // could not be retired rather than attempting an unsafe partial revert.
        state.error = Some(io::Error::other(format!(
            "AureaOS: display configuration was published but KMS finalization failed: {error}"
        )));
        return;
    }

    if let Err(error) = state
        .display_inventory
        .reconcile(state.compositor.output_manager().registry())
    {
        state.error = Some(io::Error::other(format!(
            "AureaOS: display configuration committed but public inventory refresh failed: {error}"
        )));
    }
}
