// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Window state queries and state transitions.

use super::*;

impl WindowingService {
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

    pub fn set_state(&mut self, id: WindowId, state: WindowState) -> Result<(), WindowingServiceError> {
        self.windows.get_mut(&id)
            .ok_or(WindowingServiceError::UnknownWindow)?
            .state = state;
        Ok(())
    }

    pub fn snapshot(&self) -> Vec<WindowSnapshot> {
        self.stacking.iter().filter_map(|id| self.windows.get(id))
            .filter(|window| window.mapped && window.workspace == self.workspaces.active())
            .map(|window| WindowSnapshot {
                id: window.id,
                workspace: window.workspace,
                geometry: window.geometry,
                state: window.state,
                floating: window.floating,
                focused: self.focused == Some(window.id),
            })
            .collect()
    }

    pub(super) fn topmost_mapped_in_active_workspace(&self) -> Option<WindowId> {
        self.stacking.iter().rev()
            .find(|id| self.windows.get(id)
                .is_some_and(|window| window.mapped && window.workspace == self.workspaces.active()))
            .copied()
    }
}
