// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Activation requests: raising a window on behalf of another client.
//!
//! A trusted request (the user just did something that led here) brings the
//! window forward: its workspace becomes active, it is restored if minimized,
//! raised and focused. An untrusted request never steals focus; the window is
//! only marked as wanting attention until it is focused.

use super::{WindowId, WindowingService, WindowingServiceError};

/// What an activation request did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowActivationOutcome {
    /// The window was already focused; nothing changed.
    AlreadyFocused,
    /// The window now has focus.
    Focused {
        /// Its workspace was made active first.
        workspace_switched: bool,
        /// It was minimized and has been restored.
        restored: bool,
    },
    /// Focus was left alone; the window is marked as wanting attention.
    AttentionRequested,
}

impl WindowingService {
    /// Applies an activation request for `id`. `trusted` comes from the
    /// protocol layer: true only when the token followed genuine user input.
    ///
    /// A window that is neither mapped nor minimized (still hidden by its
    /// client) cannot be activated and is reported as unknown.
    pub fn request_activation(
        &mut self,
        id: WindowId,
        trusted: bool,
    ) -> Result<WindowActivationOutcome, WindowingServiceError> {
        let window = self
            .windows
            .get(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
        let minimized = window.state == crate::WindowState::Minimized;
        if !window.mapped && !minimized {
            return Err(WindowingServiceError::UnknownWindow);
        }
        if self.focused == Some(id) {
            return Ok(WindowActivationOutcome::AlreadyFocused);
        }
        if !trusted {
            self.attention.insert(id);
            return Ok(WindowActivationOutcome::AttentionRequested);
        }

        let workspace = window.workspace;
        let workspace_switched = workspace != self.workspaces.active();
        if workspace_switched {
            self.switch_workspace(workspace)?;
        }
        if minimized {
            self.restore_window(id)?;
        } else {
            self.focus(id)?;
        }
        Ok(WindowActivationOutcome::Focused {
            workspace_switched,
            restored: minimized,
        })
    }

    /// Whether `id` asked for attention and has not been focused since.
    pub fn requests_attention(&self, id: WindowId) -> bool {
        self.attention.contains(&id)
    }

    /// Windows waiting to be noticed, in identity order.
    pub fn windows_requesting_attention(&self) -> Vec<WindowId> {
        self.attention.iter().copied().collect()
    }

    /// Drops an attention mark without focusing the window.
    pub fn clear_attention(&mut self, id: WindowId) {
        self.attention.remove(&id);
    }
}
