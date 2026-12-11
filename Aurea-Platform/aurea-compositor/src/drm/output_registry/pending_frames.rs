// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! pending frames operations for the Smithay output registry.

use super::*;

impl SmithayOutputRegistry {
    /// Lists presenters whose queued KMS frame exceeded the supplied deadline.
    /// Detection does not alter buffer ownership; callers must disable the output.
    pub(crate) fn expired_pending_frames(&self, timeout: Duration) -> Vec<OutputId> {
        self.outputs
            .iter()
            .filter_map(|(output_id, presenter)| {
                presenter
                    .pending_frame_exceeded(timeout)
                    .then_some(*output_id)
            })
            .collect()
    }

    /// Returns whether any presenter on a device still owns a submitted frame.
    pub(crate) fn device_has_pending_frames(&self, device_id: u64) -> bool {
        self.outputs.iter().any(|(output_id, presenter)| {
            ((*output_id >> 32) as u64) == device_id && presenter.has_pending_frame()
        })
    }

    /// Whether any active presenter has asynchronous cursor work to display.
    pub(crate) fn has_pending_cursor_work(&self) -> bool {
        self.outputs
            .values()
            .any(SmithayDrmOutput::has_pending_cursor_work)
    }
}
