// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! workspace transitions operations for AureaCompositor.

use super::*;

impl AureaCompositor {
    pub fn workspace_osd_active(&self) -> bool {
        self.windowing.workspace_osd_until
            .is_some_and(|deadline| std::time::Instant::now() < deadline)
    }

    /// Expires the workspace OSD after its short presentation interval.
    pub fn poll_workspace_osd(&mut self) -> bool {
        if self
            .workspace_osd_until
            .is_some_and(|deadline| std::time::Instant::now() >= deadline)
        {
            self.windowing.workspace_osd_until = None;
            self.request_all_output_frames();
            true
        } else {
            false
        }
    }

    /// Returns the eased progress and horizontal direction of the workspace transition.
    pub fn workspace_transition_progress(&self) -> Option<(f64, i8)> {
        const DURATION: std::time::Duration = std::time::Duration::from_millis(200);
        let (started, direction) = self.windowing.workspace_transition?;
        let elapsed = std::time::Instant::now().saturating_duration_since(started);
        let linear = (elapsed.as_secs_f64() / DURATION.as_secs_f64()).clamp(0.0, 1.0);
        let eased = linear * linear * (3.0 - 2.0 * linear);
        (linear < 1.0).then_some((eased, direction))
    }

    /// Ends the workspace transition once its short presentation interval elapses.
    pub fn poll_workspace_transition(&mut self) -> bool {
        const DURATION: std::time::Duration = std::time::Duration::from_millis(200);
        if self.windowing.workspace_transition.is_some_and(|(started, _)| {
            std::time::Instant::now().saturating_duration_since(started) >= DURATION
        }) {
            self.windowing.workspace_transition = None;
            self.request_all_output_frames();
            true
        } else {
            false
        }
    }
}
