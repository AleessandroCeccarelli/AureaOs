// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native display-domain runtime ownership.
//!
//! This state contains AureaOS output policy and frame scheduling only.
//! Wayland output resources and protocol objects remain at the protocol edge.

pub(super) struct DisplayRuntimeState {
    /// Authoritative AureaOS output registry and logical layout.
    pub(super) output_manager: crate::output::manager::OutputManager,
    /// Per-output frame request and completion scheduling.
    pub(super) frame_scheduler: crate::frame::FrameScheduler,
}

impl Default for DisplayRuntimeState {
    fn default() -> Self {
        Self {
            output_manager: crate::output::manager::OutputManager::new(),
            frame_scheduler: crate::frame::FrameScheduler::new(),
        }
    }
}
