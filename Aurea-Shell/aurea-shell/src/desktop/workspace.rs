// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shell-side active workspace projection for the dynamic desktop model.

/// Number of virtual workspaces created for a new session.
pub const WORKSPACE_COUNT: u8 = 4;
/// Maximum number of virtual workspaces supported by the compositor.
pub const MAX_WORKSPACE_COUNT: u8 = 16;

/// Zero-based workspace identifier.
pub type WorkspaceId = u8;

/// Owns the active virtual workspace and its current ordered count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkspaceManager {
    active: WorkspaceId,
    active_stable_id: u64,
    count: u8,
}

impl Default for WorkspaceManager {
    fn default() -> Self {
        Self {
            active: 0,
            active_stable_id: 1,
            count: WORKSPACE_COUNT,
        }
    }
}

impl WorkspaceManager {
    pub fn active(&self) -> WorkspaceId {
        self.active
    }

    /// Stable compositor-owned identity of the active workspace.
    pub fn active_stable_id(&self) -> u64 {
        self.active_stable_id
    }

    /// Synchronizes the ordered Shell projection with a compositor event.
    pub fn synchronize(&mut self, stable_id: u64, index: u8, count: u8) -> bool {
        if stable_id == 0 || count == 0 || count > MAX_WORKSPACE_COUNT || index >= count {
            return false;
        }
        self.count = count;
        self.active = index;
        self.active_stable_id = stable_id;
        true
    }

    pub fn count(&self) -> u8 {
        self.count
    }

    /// Synchronizes the Shell projection with the compositor's workspace registry.
    pub fn set_count(&mut self, count: u8) -> bool {
        if !(1..=MAX_WORKSPACE_COUNT).contains(&count) {
            return false;
        }
        self.count = count;
        if self.active >= count {
            self.active = count - 1;
        }
        true
    }

    /// Selects a workspace, returning false when the identifier is not active.
    pub fn switch_to(&mut self, workspace: WorkspaceId) -> bool {
        if workspace >= self.count {
            return false;
        }
        self.active = workspace;
        true
    }

    pub fn next(&mut self) {
        self.active = (self.active + 1) % self.count;
    }

    pub fn previous(&mut self) {
        self.active = (self.active + self.count - 1) % self.count;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/desktop_workspace_tests.rs"]
mod tests;
