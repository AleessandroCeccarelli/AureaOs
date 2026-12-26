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
        let window = self
            .windows
            .get_mut(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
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
        let window = self
            .windows
            .get_mut(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.mapped {
            return Ok(());
        }
        window.mapped = false;
        if self.focused == Some(id) {
            self.focused = self.topmost_mapped_in_active_workspace();
        }
        Ok(())
    }

    /// Minimizes a mapped window while retaining its stable identity and
    /// any geometry saved by a previous maximize operation.
    pub fn minimize_window(&mut self, id: WindowId) -> Result<(), WindowingServiceError> {
        let window = self
            .windows
            .get_mut(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.mapped || window.state == crate::WindowState::Minimized {
            return Ok(());
        }
        window.state = crate::WindowState::Minimized;
        window.mapped = false;
        if self.focused == Some(id) {
            self.focused = self.topmost_mapped_in_active_workspace();
        }
        Ok(())
    }

    /// Restores a minimized window without discarding its pre-minimize
    /// maximize geometry or changing its workspace membership.
    pub fn restore_window(&mut self, id: WindowId) -> Result<(), WindowingServiceError> {
        let window = self
            .windows
            .get_mut(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
        if window.state != crate::WindowState::Minimized {
            return Ok(());
        }
        window.mapped = true;
        window.state = if self.restore_geometries.contains_key(&id) {
            crate::WindowState::Maximized
        } else {
            crate::WindowState::Normal
        };
        if window.workspace == self.workspaces.active() {
            self.focus(id)?;
        }
        Ok(())
    }

    /// Maximizes a mapped window into a work area computed by the display
    /// policy adapter. The native service owns the exact restore geometry.
    pub fn maximize_window(
        &mut self,
        id: WindowId,
        work_area: crate::WindowGeometry,
    ) -> Result<(), WindowingServiceError> {
        self.maximize_window_to_geometry(id, work_area)
    }

    /// Maximizes a mapped window to an explicit logical geometry while
    /// retaining its exact pre-transition geometry for restoration.
    /// This also supports partial-axis maximize policies.
    pub fn maximize_window_to_geometry(
        &mut self,
        id: WindowId,
        target: crate::WindowGeometry,
    ) -> Result<(), WindowingServiceError> {
        if !target.is_valid() {
            return Err(WindowingServiceError::InvalidGeometry);
        }
        let window = self
            .windows
            .get_mut(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.mapped || window.state == crate::WindowState::Minimized {
            return Err(WindowingServiceError::UnknownWindow);
        }
        if self.restore_geometries.contains_key(&id) {
            return Ok(());
        }
        self.restore_geometries.insert(id, window.geometry);
        window.geometry = target;
        window.state = crate::WindowState::Maximized;
        Ok(())
    }

    /// Restores the exact geometry captured before maximizing.
    pub fn restore_maximized_window(&mut self, id: WindowId) -> Result<(), WindowingServiceError> {
        let window = self
            .windows
            .get_mut(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.mapped || window.state == crate::WindowState::Minimized {
            return Err(WindowingServiceError::UnknownWindow);
        }
        if let Some(geometry) = self.restore_geometries.remove(&id) {
            window.geometry = geometry;
            window.state = crate::WindowState::Normal;
        }
        Ok(())
    }

    pub fn is_minimized(&self, id: WindowId) -> bool {
        self.windows
            .get(&id)
            .is_some_and(|window| window.state == crate::WindowState::Minimized)
    }

    pub fn is_maximized(&self, id: WindowId) -> bool {
        self.restore_geometries.contains_key(&id)
    }

    /// Destroys a window and removes it from stacking and focus state.
    pub fn remove_window(&mut self, id: WindowId) -> Result<(), WindowingServiceError> {
        self.windows
            .remove(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
        self.restore_geometries.remove(&id);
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
        let window = self
            .windows
            .get(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.mapped || window.workspace != self.workspaces.active() {
            return Err(WindowingServiceError::UnknownWindow);
        }
        self.focused = Some(id);
        self.stacking.retain(|candidate| *candidate != id);
        self.stacking.push(id);
        Ok(())
    }
}
