// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Failure completion and rollback for staged display transactions.

use std::io;

use crate::server::state::WaylandState;

/// Rolls back staged KMS modes after frame preparation or rendering fails.
pub(super) fn render_failure(state: &mut WaylandState, output_id: u128, error: String) -> io::Error {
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

/// Completes the pending public request before returning the graphics error.
pub(super) fn fail_pending_display_transaction(state: &mut WaylandState, message: String) -> io::Error {
    if let Some(transaction) = state.pending_display_configuration.take() {
        transaction.complete(Err(message.clone()));
    }
    io::Error::other(message)
}
