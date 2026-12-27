// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Workspace policy operations owned by the windowing service.

use super::*;

impl WindowingService {
    pub fn workspaces(&self) -> &WorkspaceRegistry {
        &self.workspaces
    }

    pub fn active_workspace(&self) -> WorkspaceId {
        self.workspaces.active()
    }

    pub fn restore_workspace_registry(
        &mut self,
        ordered_ids: &[u64],
        active_id: u64,
        next_id: u64,
    ) -> Result<(), WindowingServiceError> {
        if !self.windows.is_empty() || !self.reserved.is_empty() {
            return Err(WindowingServiceError::UnknownWorkspace);
        }
        let replacement = WorkspaceRegistry::from_persisted(ordered_ids, active_id, next_id)
            .ok_or(WindowingServiceError::UnknownWorkspace)?;
        self.transition_focus(None)?;
        self.workspaces = replacement;
        Ok(())
    }

    pub fn create_workspace(&mut self) -> Result<WorkspaceId, WindowingServiceError> {
        self.workspaces
            .create()
            .ok_or(WindowingServiceError::IdentityExhausted)
    }

    pub fn switch_workspace(
        &mut self,
        workspace: WorkspaceId,
    ) -> Result<(), WindowingServiceError> {
        if self.workspaces.index_of(workspace).is_none() {
            return Err(WindowingServiceError::UnknownWorkspace);
        }
        if self.workspaces.active() == workspace {
            return Ok(());
        }
        let next_focus = self.topmost_mapped_in_workspace(workspace, None);
        self.transition_focus(next_focus)?;
        if !self.workspaces.switch_to(workspace) {
            return Err(WindowingServiceError::UnknownWorkspace);
        }
        Ok(())
    }

    pub fn remove_workspace(
        &mut self,
        workspace: WorkspaceId,
    ) -> Result<WorkspaceId, WindowingServiceError> {
        let mut projected = self.workspaces.clone();
        let replacement = projected
            .remove(workspace)
            .ok_or(WindowingServiceError::UnknownWorkspace)?;
        let next_focus = self.topmost_mapped_in_workspace(replacement, None);
        self.transition_focus(next_focus)?;
        let actual_replacement = self
            .workspaces
            .remove(workspace)
            .ok_or(WindowingServiceError::UnknownWorkspace)?;
        for window in self.windows.values_mut() {
            if window.workspace == workspace {
                window.workspace = actual_replacement;
            }
        }
        Ok(actual_replacement)
    }

    pub fn move_to_workspace(
        &mut self,
        id: WindowId,
        workspace: WorkspaceId,
    ) -> Result<(), WindowingServiceError> {
        if self.workspaces.index_of(workspace).is_none() {
            return Err(WindowingServiceError::UnknownWorkspace);
        }
        let window = self
            .windows
            .get(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?;
        let moved_focused_window =
            self.focused == Some(id) && workspace != self.workspaces.active();
        if moved_focused_window {
            let next_focus = self.topmost_mapped_in_workspace(self.workspaces.active(), Some(id));
            self.transition_focus(next_focus)?;
        }
        self.windows
            .get_mut(&id)
            .expect("validated window")
            .workspace = workspace;
        Ok(())
    }
}
