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

/// Owns the active virtual workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorkspaceManager {
    active: WorkspaceId,
}

impl WorkspaceManager {
    pub fn active(&self) -> WorkspaceId {
        self.active
    }

    /// Selects a workspace, returning false when the identifier is invalid.
    pub fn switch_to(&mut self, workspace: WorkspaceId) -> bool {
        if workspace >= MAX_WORKSPACE_COUNT {
            return false;
        }
        self.active = workspace;
        true
    }

    pub fn next(&mut self) {
        self.active = (self.active + 1) % WORKSPACE_COUNT;
    }

    pub fn previous(&mut self) {
        self.active = (self.active + WORKSPACE_COUNT - 1) % WORKSPACE_COUNT;
    }
}
