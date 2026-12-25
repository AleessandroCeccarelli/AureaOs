// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Window lifecycle and desktop policy coordinator.

use std::collections::{BTreeMap, BTreeSet};

use crate::{SnapEdge, WindowGeometry, WindowId, WindowRecord, WindowSnapshot, WindowState, WorkspaceId, WorkspaceRegistry};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowingServiceError {
    UnknownWindow,
    UnknownWorkspace,
    InvalidGeometry,
    IdentityExhausted,
    UnknownReservation,
}

#[derive(Debug)]
pub struct WindowingService {
    pub(super) workspaces: WorkspaceRegistry,
    pub(super) windows: BTreeMap<WindowId, WindowRecord>,
    pub(super) reserved: BTreeSet<WindowId>,
    pub(super) restore_geometries: BTreeMap<WindowId, WindowGeometry>,
    pub(super) stacking: Vec<WindowId>,
    pub(super) focused: Option<WindowId>,
    pub(super) next_window_id: u64,
    pub(super) next_stacking_order: u64,
}

impl Default for WindowingService {
    fn default() -> Self {
        Self {
            workspaces: WorkspaceRegistry::default(),
            windows: BTreeMap::new(),
            reserved: BTreeSet::new(),
            restore_geometries: BTreeMap::new(),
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

    /// Installs the persisted workspace identities before client windows are
    /// registered. Existing window records or reservations make this unsafe.
    pub fn restore_workspace_registry(
        &mut self,
        ordered_ids: &[u64],
        active_id: u64,
        next_id: u64,
    ) -> Result<(), WindowingServiceError> {
        if !self.windows.is_empty() || !self.reserved.is_empty() {
            return Err(WindowingServiceError::UnknownWorkspace);
        }
        self.workspaces = WorkspaceRegistry::from_persisted(ordered_ids, active_id, next_id)
            .ok_or(WindowingServiceError::UnknownWorkspace)?;
        self.focused = None;
        Ok(())
    }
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

    /// Returns the geometry retained for restoring a maximized window.
    pub fn restore_geometry(&self, id: WindowId) -> Option<WindowGeometry> {
        self.restore_geometries.get(&id).copied()
    }

    pub fn set_floating(&mut self, id: WindowId, floating: bool) -> Result<(), WindowingServiceError> {
        self.windows.get_mut(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?
            .floating = floating;
        Ok(())
    }

    pub fn active_workspace(&self) -> WorkspaceId { self.workspaces.active() }

    pub fn set_geometry(&mut self, id: WindowId, geometry: WindowGeometry) -> Result<(), WindowingServiceError> {
        if !geometry.is_valid() { return Err(WindowingServiceError::InvalidGeometry); }
        self.windows.get_mut(&id).ok_or(WindowingServiceError::UnknownWindow)?.geometry = geometry;
        Ok(())
    }

    /// Centers a registered window in a logical work area.
    ///
    /// The service owns the placement decision and resulting geometry. A window
    /// larger than the work area is anchored at its origin on that axis.
    pub fn center_window_in_work_area(
        &mut self,
        id: WindowId,
        work_area: WindowGeometry,
    ) -> Result<WindowGeometry, WindowingServiceError> {
        if !work_area.is_valid() {
            return Err(WindowingServiceError::InvalidGeometry);
        }
        let window = self.windows.get_mut(&id).ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.geometry.is_valid() {
            return Err(WindowingServiceError::InvalidGeometry);
        }
        let offset_x = work_area.size.width.saturating_sub(window.geometry.size.width) / 2;
        let offset_y = work_area.size.height.saturating_sub(window.geometry.size.height) / 2;
        let x = work_area.x.checked_add(i32::try_from(offset_x).map_err(|_| WindowingServiceError::InvalidGeometry)?)
            .ok_or(WindowingServiceError::InvalidGeometry)?;
        let y = work_area.y.checked_add(i32::try_from(offset_y).map_err(|_| WindowingServiceError::InvalidGeometry)?)
            .ok_or(WindowingServiceError::InvalidGeometry)?;
        let geometry = WindowGeometry::new(x, y, window.geometry.size.width, window.geometry.size.height);
        window.geometry = geometry;
        Ok(geometry)
    }

    /// Relocates a window between logical work areas while preserving its
    /// relative center position and any native maximize restore geometry.
    pub fn relocate_window_between_work_areas(
        &mut self,
        id: WindowId,
        source: WindowGeometry,
        destination: WindowGeometry,
    ) -> Result<WindowGeometry, WindowingServiceError> {
        if !source.is_valid() || !destination.is_valid() {
            return Err(WindowingServiceError::InvalidGeometry);
        }
        let window = self.windows.get(&id).ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.mapped || window.state == WindowState::Minimized {
            return Err(WindowingServiceError::UnknownWindow);
        }
        let was_maximized = self.restore_geometries.contains_key(&id);
        let placement = if was_maximized {
            *self.restore_geometries.get(&id).ok_or(WindowingServiceError::UnknownWindow)?
        } else {
            window.geometry
        };
        if !placement.is_valid() {
            return Err(WindowingServiceError::InvalidGeometry);
        }

        let width = placement.size.width.min(destination.size.width);
        let height = placement.size.height.min(destination.size.height);
        let center_x = i64::from(placement.x) + i64::from(placement.size.width) / 2;
        let center_y = i64::from(placement.y) + i64::from(placement.size.height) / 2;
        let relative_x = (center_x - i64::from(source.x)).clamp(0, i64::from(source.size.width));
        let relative_y = (center_y - i64::from(source.y)).clamp(0, i64::from(source.size.height));
        let mapped_x = i64::from(destination.x)
            + relative_x * i64::from(destination.size.width) / i64::from(source.size.width)
            - i64::from(width) / 2;
        let mapped_y = i64::from(destination.y)
            + relative_y * i64::from(destination.size.height) / i64::from(source.size.height)
            - i64::from(height) / 2;
        let x = mapped_x.clamp(
            i64::from(destination.x),
            i64::from(destination.x) + i64::from(destination.size.width) - i64::from(width),
        );
        let y = mapped_y.clamp(
            i64::from(destination.y),
            i64::from(destination.y) + i64::from(destination.size.height) - i64::from(height),
        );
        let geometry = WindowGeometry::new(
            i32::try_from(x).map_err(|_| WindowingServiceError::InvalidGeometry)?,
            i32::try_from(y).map_err(|_| WindowingServiceError::InvalidGeometry)?,
            width,
            height,
        );

        if was_maximized {
            self.restore_geometries.insert(id, geometry);
            self.windows.get_mut(&id).ok_or(WindowingServiceError::UnknownWindow)?.geometry = destination;
        } else {
            self.windows.get_mut(&id).ok_or(WindowingServiceError::UnknownWindow)?.geometry = geometry;
        }
        Ok(if was_maximized { destination } else { geometry })
    }

    /// Applies a native snap decision without depending on Wayland or output handles.
    /// The caller supplies the logical work area; the service owns the resulting geometry.
    pub fn snap_window(
        &mut self,
        id: WindowId,
        work_area: WindowGeometry,
        edge: SnapEdge,
    ) -> Result<WindowGeometry, WindowingServiceError> {
        let target = work_area.snap_region(edge).ok_or(WindowingServiceError::InvalidGeometry)?;
        let window = self.windows.get_mut(&id).ok_or(WindowingServiceError::UnknownWindow)?;
        if !window.mapped || window.state == WindowState::Minimized {
            return Err(WindowingServiceError::UnknownWindow);
        }
        self.restore_geometries.remove(&id);
        window.geometry = target;
        window.state = WindowState::Normal;
        window.floating = true;
        Ok(target)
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

    pub(super) fn topmost_mapped_in_active_workspace(&self) -> Option<WindowId> {
        self.stacking.iter().rev().find(|id| self.windows.get(id)
            .is_some_and(|window| window.mapped && window.workspace == self.workspaces.active())).copied()
    }
}
