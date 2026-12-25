// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinates the output frame pipeline; implementation details live in focused modules.

mod dispatch;
mod failures;
mod smithay_gles_backend;
mod timeouts;

use std::io;

use crate::server::state::WaylandState;

/// Processes display recovery first, then dispatches frames for eligible outputs.
pub(super) fn render_pending_outputs(state: &mut WaylandState) -> io::Result<()> {
    timeouts::retire_expired_outputs(state)?;
    match state.smithay_outputs.retry_invalidated_mode_batch() {
        Ok(true) => super::display_configuration::discard_invalidated_if_rolled_back(state),
        Ok(false) => return Ok(()),
        Err(error) => {
            return Err(io::Error::other(format!(
                "AureaOS: retrying invalidated KMS mode transaction failed: {error}"
            )));
        }
    }
    dispatch::dispatch_pending_frames(state)
}
