// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Window lifecycle and desktop policy coordinator.

use std::collections::BTreeMap;

use crate::{WindowGeometry, WindowId, WindowRecord, WindowSnapshot, WindowState, WorkspaceId, WorkspaceRegistry};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowingServiceError {
    UnknownWindow,
    UnknownWorkspace,
    InvalidGeometry,
    IdentityExhausted,
}

#[derive(Debug)]
pub struct WindowingService {
    workspaces: WorkspaceRegistry,
    windows: BTreeMap<WindowId, WindowRecord>,
    stacking: Vec<WindowId>,
    focused: Option<WindowId>,
    next_window_id: u64,
    next_stacking_order: u64,
}

impl Default for WindowingService {
    fn default() -> Self {
        Self {
            workspaces: WorkspaceRegistry::default(),
            windows: BTreeMap::new(),
            stacking: Vec::new(),
            focused: None,
            next_window_id: 1,
            next_stacking_order: 0,
        }
    }
}

impl WindowingService {
    pub fn new() -> Self { Self::default() }

    pub fn workspaces(&self) -> &WorkspaceRegistry { &self.workspaces }
    pub fn create_workspace(&mut self) -> Result<WorkspaceId, WindowingServiceError> {
        self.workspaces.create().ok_or(WindowingServiceError::IdentityExhausted)
    }

    pub fn switch_workspace(&mut self, workspace: WorkspaceId) -> Result<(), WindowingServiceError> {
        if !self.workspaces.switch_to(workspace) {
            return Err(WindowingServiceError::UnknownWorkspace);
        }
        self.focused = self.topmost_mapped_in_active_workspace();
        Ok(())
    }

    /// Removes a workspace and migrates its windows to the replacement workspace.
    /// Window identities and stacking order remain stable across the migration.
    pub fn remove_workspace(&mut self, workspace: WorkspaceId) -> Result<WorkspaceId, WindowingServiceError> {
        let replacement = self.workspaces.remove(workspace)
            .ok_or(WindowingServiceError::UnknownWorkspace)?;
        for window in self.windows.values_mut() {
            if window.workspace == workspace {
                window.workspace = replacement;
            }
        }
        self.focused = self.topmost_mapped_in_active_workspace();
        Ok(replacement)
    }

    pub fn window(&self, id: WindowId) -> Option<&WindowRecord> {
        self.windows.get(&id)
    }

    pub fn focused_window(&self) -> Option<WindowId> {
        self.focused
    }

    pub fn set_floating(&mut self, id: WindowId, floating: bool) -> Result<(), WindowingServiceError> {
        self.windows.get_mut(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?
            .floating = floating;
        Ok(())
    }

    pub fn active_workspace(&self) -> WorkspaceId { self.workspaces.active() }

    /// Reserves a stable identity before the Wayland adapter receives the
    /// first committed geometry. Reservation does not create a visible window.
    pub fn reserve_window_id(&mut self) -> Result<WindowId, WindowingServiceError> {
        let id = WindowId::new(self.next_window_id)
            .ok_or(WindowingServiceError::IdentityExhausted)?;
        self.next_window_id = self.next_window_id.checked_add(1)
            .ok_or(WindowingServiceError::IdentityExhausted)?;
        Ok(id)
    }

    /// Registers the first authoritative geometry for a previously reserved identity.
    pub fn register_reserved_window(
        &mut self,
        id: WindowId,
        geometry: WindowGeometry,
    ) -> Result<(), WindowingServiceError> {
        if !geometry.is_valid() {
            return Err(WindowingServiceError::InvalidGeometry);
        }
        if self.windows.contains_key(&id) {
            return Err(WindowingServiceError::IdentityExhausted);
        }
        let stacking_order = self.next_stacking_order;
        self.next_stacking_order = self.next_stacking_order.checked_add(1)
            .ok_or(WindowingServiceError::IdentityExhausted)?;
        self.windows.insert(id, WindowRecord {
            id,
            workspace: self.workspaces.active(),
            geometry,
            state: WindowState::Normal,
            floating: false,
            mapped: false,
            stacking_order,
        });
        self.stacking.push(id);
        Ok(())
    }

    pub fn register_window(&mut self, geometry: WindowGeometry) -> Result<WindowId, WindowingServiceError> {
        if !geometry.is_valid() { return Err(WindowingServiceError::InvalidGeometry); }
        let id = WindowId::new(self.next_window_id).ok_or(WindowingServiceError::IdentityExhausted)?;
        self.next_window_id = self.next_window_id.checked_add(1).ok_or(WindowingServiceError::IdentityExhausted)?;
        let stacking_order = self.next_stacking_order;
        self.next_stacking_order = self.next_stacking_order.checked_add(1).ok_or(WindowingServiceError::IdentityExhausted)?;
        let record = WindowRecord {
            id, workspace: self.workspaces.active(), geometry, state: WindowState::Normal,
            floating: false, mapped: false, stacking_order,
        };
        self.windows.insert(id, record);
        self.stacking.push(id);
        Ok(id)
    }

    pub fn map_window(&mut self, id: WindowId) -> Result<(), WindowingServiceError> {
        let window = self.windows.get_mut(&id).ok_or(WindowingServiceError::UnknownWindow)?;
        window.mapped = true;
        self.focus(id)
    }

    pub fn remove_window(&mut self, id: WindowId) -> Result<(), WindowingServiceError> {
        self.windows.remove(&id).ok_or(WindowingServiceError::UnknownWindow)?;
        self.stacking.retain(|candidate| *candidate != id);
        if self.focused == Some(id) { self.focused = self.topmost_mapped_in_active_workspace(); }
        Ok(())
    }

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

    pub fn set_geometry(&mut self, id: WindowId, geometry: WindowGeometry) -> Result<(), WindowingServiceError> {
        if !geometry.is_valid() { return Err(WindowingServiceError::InvalidGeometry); }
        self.windows.get_mut(&id).ok_or(WindowingServiceError::UnknownWindow)?.geometry = geometry;
        Ok(())
    }

    pub fn set_state(&mut self, id: WindowId, state: WindowState) -> Result<(), WindowingServiceError> {
        self.windows.get_mut(&id).ok_or(WindowingServiceError::UnknownWindow)?.state = state;
        Ok(())
    }

    pub fn move_to_workspace(&mut self, id: WindowId, workspace: WorkspaceId) -> Result<(), WindowingServiceError> {
        if self.workspaces.index_of(workspace).is_none() { return Err(WindowingServiceError::UnknownWorkspace); }
        let window = self.windows.get_mut(&id).ok_or(WindowingServiceError::UnknownWindow)?;
        window.workspace = workspace;
        let moved_focused_window = self.focused == Some(id) && workspace != self.workspaces.active();
        if moved_focused_window {
            self.focused = None;
            self.focused = self.topmost_mapped_in_active_workspace();
        }
        Ok(())
    }

    pub fn snapshot(&self) -> Vec<WindowSnapshot> {
        self.stacking.iter().filter_map(|id| self.windows.get(id))
            .filter(|window| window.mapped && window.workspace == self.workspaces.active())
            .map(|window| WindowSnapshot {
                id: window.id, workspace: window.workspace, geometry: window.geometry,
                state: window.state, floating: window.floating, focused: self.focused == Some(window.id),
            }).collect()
    }

    fn topmost_mapped_in_active_workspace(&self) -> Option<WindowId> {
        self.stacking.iter().rev().find(|id| self.windows.get(id)
            .is_some_and(|window| window.mapped && window.workspace == self.workspaces.active())).copied()
    }
}
