// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Window visibility, focus and destruction transitions.
//!
//! This module owns lifecycle transitions only. Geometry, workspace policy
//! and protocol-resource translation remain in their respective services.

use crate::{WindowId, WindowingService, WindowingServiceError};

impl WindowingService {
    /// Makes a registered window visible and gives it keyboard focus.
    pub fn map_window(&mut self, id: WindowId) -> Result<(), WindowingServiceError> {
        let window = self.windows.get_mut(&id).ok_or(WindowingServiceError::UnknownWindow)?;
        if window.mapped {
            return Ok(());
        }
        window.mapped = true;
        let belongs_to_active_workspace = window.workspace == self.workspaces.active();
        // Mapping alone must not steal focus from an already active client.
        // The compositor's seat-focus adapter remains the authority.
        if belongs_to_active_workspace && self.focused.is_none() {
            self.focus(id)?;
        }
        Ok(())
    }

    /// Hides a window without destroying its identity or workspace placement.
    ///
    /// If it owned focus, focus moves to the topmost remaining mapped window
    /// in the active workspace.
    pub fn unmap_window(&mut self, id: WindowId) -> Result<(), WindowingServiceError> {
        let window = self.windows.get_mut(&id).ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.mapped {
            return Ok(());
        }
        window.mapped = false;
        if self.focused == Some(id) {
            self.focused = self.topmost_mapped_in_active_workspace();
        }
        Ok(())
    }

    /// Destroys a window and removes it from stacking and focus state.
    pub fn remove_window(&mut self, id: WindowId) -> Result<(), WindowingServiceError> {
        self.windows.remove(&id).ok_or(WindowingServiceError::UnknownWindow)?;
        self.stacking.retain(|candidate| *candidate != id);
        if self.focused == Some(id) {
            self.focused = self.topmost_mapped_in_active_workspace();
        }
        Ok(())
    }

    /// Clears keyboard focus when the compositor seat has no client target.
    pub fn clear_focus(&mut self) {
        self.focused = None;
    }

    /// Focuses a mapped window belonging to the active workspace.
    pub fn focus(&mut self, id: WindowId) -> Result<(), WindowingServiceError> {
        let window = self.windows.get(&id).ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.mapped || window.workspace != self.workspaces.active() {
            return Err(WindowingServiceError::UnknownWindow);
        }
        self.focused = Some(id);
        self.stacking.retain(|candidate| *candidate != id);
        self.stacking.push(id);
        Ok(())
    }
}
