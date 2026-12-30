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
    /// Makes a registered window visible. It receives focus only when no
    /// window is currently focused in the active workspace.
    pub fn map_window(&mut self, id: WindowId) -> Result<(), WindowingServiceError> {
        let window = self
            .windows
            .get(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
        if window.mapped {
            return Ok(());
        }
        let should_focus = window.workspace == self.workspaces.active() && self.focused.is_none();
        if should_focus {
            self.transition_focus(Some(id))?;
            self.stacking.retain(|candidate| *candidate != id);
            self.stacking.push(id);
        }
        self.windows.get_mut(&id).expect("validated window").mapped = true;
        Ok(())
    }

    /// Hides a window without destroying its identity or workspace placement.
    pub fn unmap_window(&mut self, id: WindowId) -> Result<(), WindowingServiceError> {
        let window = self
            .windows
            .get(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.mapped {
            return Ok(());
        }
        if self.focused == Some(id) {
            let next = self.topmost_mapped_in_workspace(self.workspaces.active(), Some(id));
            self.transition_focus(next)?;
        }
        self.windows.get_mut(&id).expect("validated window").mapped = false;
        Ok(())
    }

    /// Minimizes a mapped window while retaining its stable identity and geometry.
    pub fn minimize_window(&mut self, id: WindowId) -> Result<(), WindowingServiceError> {
        let window = self
            .windows
            .get(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.mapped || window.state == crate::WindowState::Minimized {
            return Ok(());
        }
        if self.focused == Some(id) {
            let next = self.topmost_mapped_in_workspace(self.workspaces.active(), Some(id));
            self.transition_focus(next)?;
        }
        let window = self.windows.get_mut(&id).expect("validated window");
        window.state = crate::WindowState::Minimized;
        window.mapped = false;
        Ok(())
    }

    /// Restores a minimized window and focuses it when it belongs to the active workspace.
    pub fn restore_window(&mut self, id: WindowId) -> Result<(), WindowingServiceError> {
        let window = self
            .windows
            .get(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
        if window.state != crate::WindowState::Minimized {
            return Ok(());
        }
        let should_focus = window.workspace == self.workspaces.active();
        if should_focus {
            self.transition_focus(Some(id))?;
            self.stacking.retain(|candidate| *candidate != id);
            self.stacking.push(id);
        }
        let window = self.windows.get_mut(&id).expect("validated window");
        window.mapped = true;
        window.state = if self.restore_geometries.contains_key(&id) {
            crate::WindowState::Maximized
        } else {
            crate::WindowState::Normal
        };
        Ok(())
    }

    pub fn maximize_window(
        &mut self,
        id: WindowId,
        work_area: crate::WindowGeometry,
    ) -> Result<(), WindowingServiceError> {
        self.maximize_window_to_geometry(id, work_area)
    }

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
            .get(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.mapped || window.state == crate::WindowState::Minimized {
            return Err(WindowingServiceError::UnknownWindow);
        }
        if self.restore_geometries.contains_key(&id) {
            return Ok(());
        }
        let previous_geometry = window.geometry;
        self.restore_geometries.insert(id, previous_geometry);
        let window = self.windows.get_mut(&id).expect("validated window");
        window.geometry = target;
        window.state = crate::WindowState::Maximized;
        Ok(())
    }

    pub fn restore_maximized_window(&mut self, id: WindowId) -> Result<(), WindowingServiceError> {
        let window = self
            .windows
            .get(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.mapped || window.state == crate::WindowState::Minimized {
            return Err(WindowingServiceError::UnknownWindow);
        }
        if let Some(geometry) = self.restore_geometries.remove(&id) {
            let window = self.windows.get_mut(&id).expect("validated window");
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
        if !self.windows.contains_key(&id) {
            return Err(WindowingServiceError::UnknownWindow);
        }
        if self.focused == Some(id) {
            let next = self.topmost_mapped_in_workspace(self.workspaces.active(), Some(id));
            self.transition_focus(next)?;
        }
        self.windows.remove(&id);
        self.restore_geometries.remove(&id);
        self.attention.remove(&id);
        self.placed.remove(&id);
        if let Some(app) = self.cascaded.remove(&id) {
            self.cascade.closed(&app);
        }
        self.stacking.retain(|candidate| *candidate != id);
        Ok(())
    }

    /// Clears keyboard focus when the compositor seat has no client target.
    pub fn clear_focus(&mut self) -> Result<(), WindowingServiceError> {
        self.transition_focus(None)?;
        Ok(())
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
        self.transition_focus(Some(id))?;
        self.stacking.retain(|candidate| *candidate != id);
        self.stacking.push(id);
        Ok(())
    }
}
