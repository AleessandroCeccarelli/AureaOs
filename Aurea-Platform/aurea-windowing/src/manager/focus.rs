// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Authoritative focus identity and generation transitions.

use super::{WindowId, WindowingService, WindowingServiceError};

/// Immutable focus identity and freshness value captured from one transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowFocusSnapshot {
    pub focused_window: Option<WindowId>,
    pub generation: u64,
}

impl WindowingService {
    /// Returns focus identity and generation from the same authoritative state.
    pub fn focus_snapshot(&self) -> WindowFocusSnapshot {
        WindowFocusSnapshot {
            focused_window: self.focused,
            generation: self.focus_generation,
        }
    }

    /// Changes focus atomically. No-op transitions do not consume a generation.
    pub(crate) fn transition_focus(
        &mut self,
        next: Option<WindowId>,
    ) -> Result<bool, WindowingServiceError> {
        if self.focused == next {
            return Ok(false);
        }
        let generation = self
            .focus_generation
            .checked_add(1)
            .ok_or(WindowingServiceError::FocusGenerationExhausted)?;
        self.focused = next;
        if let Some(id) = next {
            self.attention.remove(&id);
        }
        self.focus_generation = generation;
        Ok(true)
    }
}
