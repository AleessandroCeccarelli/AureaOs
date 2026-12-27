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

    pub fn snapshot(&self) -> Vec<WindowSnapshot> {
        self.stacking
            .iter()
            .filter_map(|id| self.windows.get(id))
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

    pub(crate) fn topmost_mapped_in_workspace(
        &self,
        workspace: crate::WorkspaceId,
        excluding: Option<WindowId>,
    ) -> Option<WindowId> {
        self.stacking.iter().rev().find_map(|id| {
            if Some(*id) == excluding {
                return None;
            }
            self.windows
                .get(id)
                .and_then(|window| (window.mapped && window.workspace == workspace).then_some(*id))
        })
    }

    pub(crate) fn topmost_mapped_in_active_workspace(&self) -> Option<WindowId> {
        self.topmost_mapped_in_workspace(self.workspaces.active(), None)
    }
}
